/** The analysis on the Analyze screen and the engine that thinks about it. Both live in Rust. */

import { Channel } from '@tauri-apps/api/core';
import {
	commands,
	type AnalysisDto_Serialize as Analysis,
	type EngineSettingsDto_Serialize as EngineSettings,
	type RefusalDto as Refusal,
	type StudyChangeDto as Change
} from '#lib/bindings.ts';
import type { Color } from '#lib/chess/fen.ts';
import { messageOf } from '#lib/errors.ts';
import { remembered } from '#lib/layout/remembered.svelte.ts';
import { alternative, lastOf, movesById, type Study, type StudyMove } from './move-rows.ts';
import { START } from './setup.svelte.ts';
import { evaluationOf, outcomeOf, type Evaluation } from './score.ts';

export type { Analysis, Change, EngineSettings, Refusal };

const start: StudyMove = {
	id: 0,
	parent: null,
	children: [],
	san: '',
	uci: '',
	fen: START,
	isCheck: false,
	status: 'ongoing',
	comment: '',
	glyphs: []
};

/** What is shown until Rust has answered. */
const EMPTY: Study = {
	revision: 0,
	moves: [start],
	white: null,
	black: null,
	result: '*',
	canUndo: false,
	isSaved: false
};

export type Step = 'first' | 'previous' | 'next' | 'last' | 'lineAbove' | 'lineBelow';

export class Analyze {
	study = $state.raw<Study>(EMPTY);
	/** The move whose position is on the board. */
	at = $state(0);
	orientation = $state<Color>('w');
	/** Show what the other side threatens, not the best moves. */
	threat = $state(false);
	/** Why the engine could not be asked. */
	engineError = $state<string | null>(null);

	#news = $state.raw<Analysis | null>(null);
	/** Goes up with each wish, so that late news about an earlier position is told apart. */
	#wish = $state(0);
	#nothingToFind = $state(false);
	/** The last evaluation, until there is one of the position on the board. */
	#evaluation = $state.raw<Evaluation | null>(null);

	readonly moves = $derived(movesById(this.study));
	readonly current: StudyMove = $derived(this.moves.get(this.at) ?? this.study.moves[0]!);
	/** What the engine says about the position on the board. `null` until it says something. */
	readonly news = $derived(this.#news?.id === this.#wish ? this.#news : null);
	/** In check there is no threat to look for. */
	readonly nothingToFind = $derived(this.threat && this.#nothingToFind);

	get evaluation(): Evaluation | null {
		return outcomeOf(this.current) ?? this.#evaluation;
	}

	/** Reads the analysis, and listens to the engine from now on. */
	watch = async (): Promise<void> => {
		try {
			await commands.watchAnalysis(new Channel<Analysis>((news) => this.#hear(news)));
			this.#show(await commands.study());
		} catch (e) {
			this.engineError = messageOf(e);
		}
	};

	#hear(news: Analysis): void {
		this.#news = news;
		// The side to move isn't the one that threatens, so a threat says nothing about who is better.
		if (news.id === this.#wish && !this.threat)
			this.#evaluation = evaluationOf(news.lines) ?? this.#evaluation;
	}

	/** Lets the engine think about the position on the board. */
	think = async (): Promise<void> => {
		const id = (this.#wish += 1);
		this.engineError = null;
		this.#nothingToFind = false;
		try {
			const order = { id, at: this.at, lines: remembered.engine.lines, isThreat: this.threat };
			const isAsked = await commands.startAnalysis(order);
			if (id !== this.#wish) return;
			this.#nothingToFind = !isAsked;
			if (!isAsked) await commands.stopAnalysis((this.#wish += 1));
		} catch (e) {
			if (id === this.#wish) this.engineError = messageOf(e);
		}
	};

	stop = async (): Promise<void> => {
		this.#wish += 1;
		this.#evaluation = null;
		await commands.stopAnalysis(this.#wish).catch(() => {});
	};

	/** Changes the analysis. Returns why a text could not be loaded, and throws what else went wrong. */
	change = async (change: Change): Promise<Refusal | null> => {
		const answer = await commands.changeStudy(this.current.id, change);
		if (answer.kind === 'refused') return answer.reason;
		if (this.#show(answer.study)) this.at = answer.at;
		return null;
	};

	save = async (): Promise<void> => void this.#show(await commands.saveStudy());

	/** Shows this answer, unless a newer one was faster. */
	#show(study: Study): boolean {
		if (study.revision <= this.study.revision) return false;
		this.study = study;
		return true;
	}

	/** Where a step leads, or `null` if there is nothing. */
	target(step: Step): number | null {
		const { id, parent, children } = this.current;
		switch (step) {
			case 'first':
				return id === 0 ? null : 0;
			case 'previous':
				return parent;
			case 'next':
				return children[0] ?? null;
			case 'last':
				return children.length === 0 ? null : lastOf(this.moves, id);
			case 'lineAbove':
				return alternative(this.moves, id, -1);
			case 'lineBelow':
				return alternative(this.moves, id, 1);
		}
	}

	go = (step: Step): void => {
		this.at = this.target(step) ?? this.at;
	};
}

export const analyze = new Analyze();

/** What the engine may use, for the Settings screen. */
class EngineOptions {
	/** `null` until they are read. */
	settings = $state.raw<EngineSettings | null>(null);
	error = $state<string | null>(null);

	load = () => this.#run(async () => {});

	set = (threads: number | null, hashMb: number | null) =>
		this.#run(() => commands.setEngineSettings(threads, hashMb));

	/** Reads them again after each change, so that the page never shows one that wasn't saved. */
	async #run(change: () => Promise<unknown>): Promise<void> {
		this.error = null;
		try {
			await change();
			this.settings = await commands.engineSettings();
		} catch (e) {
			this.error = messageOf(e);
		}
	}
}

export const engineOptions = new EngineOptions();
