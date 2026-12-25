import { expect, it } from 'vitest';
import type { GameDto_Serialize as Game, LessonDto_Serialize as Lesson } from '#lib/bindings.ts';
import {
	aboutPuzzle,
	changeText,
	clockText,
	gameText,
	lessonText,
	movesOf,
	spokenChange,
	timeText
} from './format.ts';

const move = (san: string, fen: string) => ({
	san,
	fen,
	uci: '',
	isCheck: false,
	status: 'ongoing' as const
});

it('numbers the moves, whoever begins', () => {
	const before = '8/8/8/8/8/8/8/8 b - - 0 26';
	const moves = [
		move('Qd6', '8/8/8/8/8/8/8/8 w - - 1 27'),
		move('Rd8', '8/8/8/8/8/8/8/8 b - - 2 27'),
		move('Qxd8', '8/8/8/8/8/8/8/8 w - - 0 28')
	];
	expect(movesOf(before, moves)).toEqual(['26... Qd6', '27. Rd8', 'Qxd8']);
	expect(movesOf(moves[0]!.fen, moves.slice(1))).toEqual(['27. Rd8', 'Qxd8']);
});

// Verifies: FR-TAC-02
it('says how the rating changed', () => {
	expect([changeText(14), changeText(0), changeText(-11)]).toEqual(['+14', '+0', '−11']);
	expect(spokenChange(14, 1690)).toContain('1690');
	expect(spokenChange(-11, 1665)).toContain('11');
});

it('says how long it took, from a minute on in minutes', () => {
	expect(timeText(38)).toBe('38 seconds');
	expect(timeText(134)).toBe('2 minutes');
});

// Verifies: FR-TAC-07
it('writes the time as a chess clock does', () => {
	expect([300, 65, 9, 0].map(clockText)).toEqual(['5:00', '1:05', '0:09', '0:00']);
});

it('says what a puzzle was about, also without themes', () => {
	const result = { solved: true, change: null, seconds: 9, puzzleRating: 1913 };
	expect(aboutPuzzle({ ...result, themes: ['fork', 'pin'] })).toContain('1913');
	expect(aboutPuzzle({ ...result, themes: [] })).not.toContain('Themes');
});

// Verifies: FR-TAC-05
it('names the game by its opponent, and by its day if that is known', () => {
	const game = { white: 'Ann', black: 'Ben', mySide: 'white', playedOn: '2026-12-18' } as Game;
	expect(gameText(game)).toBe('Your game against Ben, 18 Dec 2026');
	expect(gameText({ ...game, mySide: 'black', playedOn: null })).toBe('Your game against Ann');
});

// Verifies: FR-TAC-05
it('says what was played in the game, also when nothing explains why it was wrong', () => {
	const lesson: Lesson = {
		played: 'Bg5',
		label: 'blunder',
		best: 'Nxd4',
		answer: 'Nxe2+',
		explanation: { kind: 'misses', tactic: null, gain: { kind: 'back' } }
	};
	const write = (san: string) => `<${san}>`;
	expect(lessonText(lesson, write)).toBe(
		'In the game you played <Bg5>, a blunder. Misses <Nxd4>, which wins back the lost material.'
	);
	expect(lessonText({ ...lesson, label: 'mistake', explanation: null }, write)).toBe(
		'In the game you played <Bg5>, a mistake.'
	);
});
