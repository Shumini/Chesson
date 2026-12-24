/** The sentences that say what was wrong with a move (FR-REV-07). `docs/spec/tactics.md` says when each is true. */

import type {
	ExplanationDto_Serialize as Explanation,
	GainDto_Serialize as Gain,
	PlacedDto,
	TacticDto
} from '#lib/bindings.ts';
import { listed } from '#lib/locale.ts';
import { m } from '#lib/paraglide/messages.js';

export type { Explanation };

/** What an explanation needs beside itself. */
export interface Situation {
	/** The best move instead of the one that was played, in SAN. */
	best: string;
	/** The other side's best answer to the one that was played, in SAN. `null` if the game is over. */
	answer: string | null;
	/** The player's chance to win before and after the move, in percent. */
	before: number;
	after: number;
}

// Tracked in #122: the names of pieces and of what is won are parts of a sentence, which other languages can't use.
const the = ({ role }: Pick<PlacedDto, 'role'>) => m.explain_piece({ role });
const theOn = (piece: PlacedDto) => m.explain_piece_on(piece);

/** `the king and the rook`, and with their squares where two are alike. */
function all(pieces: readonly PlacedDto[]): string {
	const isClear = new Set(pieces.map(({ role }) => role)).size === pieces.length;
	return listed(pieces.map(isClear ? the : theOn));
}

type Won = Exclude<Gain, { kind: 'promotion' }>;

/** What is won, as it stands after "wins". */
function won(gain: Won): string {
	switch (gain.kind) {
		case 'piece':
			return gain.square === null ? the(gain) : theOn({ role: gain.role, square: gain.square });
		case 'trade':
			return m.explain_trade(gain);
		case 'pawns':
			return m.explain_pawns(gain);
		case 'back':
			return m.explain_lost_material();
		case 'material':
			return m.explain_material();
	}
}

const ALLOWS = {
	fork: m.explain_allows_fork,
	pin: m.explain_allows_pin,
	pinBy: m.explain_allows_pin_by,
	useOfPin: m.explain_allows_use_of_pin,
	skewer: m.explain_allows_skewer,
	skewerBy: m.explain_allows_skewer_by,
	discoveredAttack: m.explain_allows_discovered_attack,
	mateThreat: m.explain_allows_mate_threat,
	hangingPiece: m.explain_allows_hanging,
	promotion: m.explain_allows_promotion,
	gain: m.explain_allows_gain
};

const MISSES: typeof ALLOWS = {
	fork: m.explain_misses_fork,
	pin: m.explain_misses_pin,
	pinBy: m.explain_misses_pin_by,
	useOfPin: m.explain_misses_use_of_pin,
	skewer: m.explain_misses_skewer,
	skewerBy: m.explain_misses_skewer_by,
	discoveredAttack: m.explain_misses_discovered_attack,
	mateThreat: m.explain_misses_mate_threat,
	hangingPiece: m.explain_misses_hanging,
	promotion: m.explain_misses_promotion,
	gain: m.explain_misses_gain
};

/** How a move wins something. `san` is the move, and `move` is how it is written in the sentence. */
function wins(say: typeof ALLOWS, san: string, move: string, tactic: TacticDto | null, what: Gain): string {
	if (what.kind === 'promotion') return say.promotion({ move });
	const gain = won(what);
	if (!tactic) return say.gain({ move, gain });
	const { motif, by, targets, isNew } = tactic;
	const [front, behind] = targets as [PlacedDto, PlacedDto];
	// The piece that moves can also open the way for another one.
	const isMover = san.includes(by.square);
	switch (motif) {
		case 'fork':
			return say.fork({ move, targets: all(targets), gain });
		case 'pin': {
			const pin = { move, by: theOn(by), front: theOn(front), behind: the(behind), gain };
			if (!isNew) return say.useOfPin(pin);
			return isMover ? say.pin(pin) : say.pinBy(pin);
		}
		case 'skewer':
			return isMover
				? say.skewer({ move, targets: all(targets), gain })
				: say.skewerBy({ move, by: theOn(by), targets: all(targets), gain });
		case 'discoveredAttack':
			return say.discoveredAttack({ move, by: theOn(by), targets: all(targets), gain });
		case 'mateThreat':
			return say.mateThreat({ move, gain });
		case 'hangingPiece':
			return say.hangingPiece({ move, piece: theOn(front) });
	}
}

/** What was wrong with a move, in one or two sentences. `write` says how a move stands in them. */
export function explain(
	explanation: Explanation,
	{ best, answer, before, after }: Situation,
	write: (san: string) => string
): string {
	const reply = answer ?? '';
	switch (explanation.kind) {
		case 'allowsMate': {
			const { moves: count, wasThreatened } = explanation;
			const move = write(reply);
			return wasThreatened ? m.explain_overlooks_mate({ move }) : m.explain_allows_mate({ count, move });
		}
		case 'missesMate':
			return m.explain_misses_mate({ count: explanation.moves, move: write(best) });
		case 'stalemates':
			return m.explain_stalemate();
		case 'allows':
			return wins(ALLOWS, reply, write(reply), explanation.tactic, explanation.gain);
		case 'misses':
			return wins(MISSES, best, write(best), explanation.tactic, explanation.gain);
		case 'weakens': {
			const falls = {
				noLongerWinning: m.explain_no_longer_winning,
				nowLosing: m.explain_now_losing,
				worse: m.explain_worse
			}[explanation.swing];
			const percent = { before: Math.round(before), after: Math.round(after) };
			const next = answer === null ? '' : m.explain_best_answer({ move: write(answer) });
			return [falls(percent), next].filter(Boolean).join(' ');
		}
	}
}

/** The same in a few words. `null` where only the chance to win says something. */
export function inShort(explanation: Explanation): string | null {
	switch (explanation.kind) {
		case 'allowsMate':
			return m.explain_short_allows_mate({ count: explanation.moves });
		case 'missesMate':
			return m.explain_short_misses_mate({ count: explanation.moves });
		case 'stalemates':
			return m.explain_short_stalemate();
		case 'weakens':
			return null;
	}
	const { kind, tactic, gain } = explanation;
	const isAllowed = kind === 'allows';
	if (gain.kind === 'promotion') {
		return isAllowed ? m.explain_short_lets_promote() : m.explain_short_misses_promotion();
	}
	if (tactic && tactic.motif !== 'hangingPiece') {
		return (isAllowed ? m.explain_short_allows : m.explain_short_misses)({ motif: tactic.motif });
	}
	if (gain.kind === 'back') return isAllowed ? m.explain_short_gives_back() : m.explain_short_misses_back();
	return (isAllowed ? m.explain_short_loses : m.explain_short_misses_gain)({
		gain: gain.kind === 'piece' ? the(gain) : won(gain)
	});
}
