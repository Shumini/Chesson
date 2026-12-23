/** Analyses for the stories and tests of the Analyze screen. In the app they come from Rust. */

import type { StudyDto_Serialize as Study } from '#lib/bindings.ts';
import { START } from './chessboard-positions.ts';

/** A move by its SAN, the id of the move before it and the position after it. Ids count from 1. */
type Played = [san: string, parent: number, fen: string, more?: Partial<Study['moves'][number]>];

/** The analysis in which these moves were played, in this order. The first one after a move is the main line. */
export function study(fen: string, played: Played[], more: Partial<Study> = {}): Study {
	const base = { uci: '', isCheck: false, status: 'ongoing' as const, comment: '', glyphs: [] };
	const moves: Study['moves'] = [{ ...base, id: 0, parent: null, children: [], san: '', fen }];
	played.forEach(([san, parent, fen, more], i) => {
		moves.push({ ...base, id: i + 1, parent, children: [], san, fen, ...more });
		moves[parent]!.children.push(i + 1);
	});
	return {
		revision: 1,
		moves,
		white: null,
		black: null,
		result: '*',
		canUndo: played.length > 0,
		isSaved: false,
		...more
	};
}

export const EMPTY = study(START.fen, []);

const E4 = 'rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1';
const E5 = 'rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2';
const NF3 = 'rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 1 2';
const C5 = 'rnbqkbnr/pp1ppppp/8/2p5/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2';
const SICILIAN = 'rnbqkbnr/pp1ppppp/8/2p5/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 1 2';

/** 1. e4 e5 (1... c5 2. Nf3 {...} d6 (2... Nc6 3. d4)) (1... e6) 2. Nf3 {...} Nc6 */
export const SIDE_LINES = study(START.fen, [
	['e4', 0, E4, { uci: 'e2e4' }],
	['e5', 1, E5, { uci: 'e7e5' }],
	['Nf3', 2, NF3, { uci: 'g1f3', comment: 'Attacks the pawn' }],
	['Nc6', 3, 'r1bqkbnr/pppp1ppp/2n5/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 2 3', { uci: 'b8c6' }],
	['c5', 1, C5, { uci: 'c7c5' }],
	['Nf3', 5, SICILIAN, { uci: 'g1f3', comment: 'The open Sicilian' }],
	['d6', 6, 'rnbqkbnr/pp2pppp/3p4/2p5/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 0 3', { uci: 'd7d6' }],
	['Nc6', 6, 'r1bqkbnr/pp1ppppp/2n5/2p5/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 2 3', { uci: 'b8c6' }],
	['d4', 8, 'r1bqkbnr/pp1ppppp/2n5/2p5/3PP3/5N2/PPP2PPP/RNBQKB1R b KQkq - 0 3', { uci: 'd2d4' }],
	['e6', 1, 'rnbqkbnr/pppp1ppp/4p3/8/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2', { uci: 'e7e6' }]
]);
