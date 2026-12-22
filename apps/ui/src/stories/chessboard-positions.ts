/**
 * Positions and their legal moves for the board stories. In the app the legal moves come from
 * Rust's `legalMoves`; here they are written out by hand for each position.
 */
import type { LegalMove } from '#lib/board/moves.ts';

function moves(list: string): LegalMove[] {
	return list.split(' ').map((uci) => ({
		from: uci.slice(0, 2),
		to: uci.slice(2, 4),
		promotion: uci.slice(4) || null
	}));
}

export const START = {
	fen: 'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1',
	dests: moves(
		'a2a3 a2a4 b2b3 b2b4 c2c3 c2c4 d2d3 d2d4 e2e3 e2e4 f2f3 f2f4 g2g3 g2g4 h2h3 h2h4 b1a3 b1c3 g1f3 g1h3'
	)
};

/** White pawn on e7, one step from promoting. */
export const PROMOTION = {
	fen: '8/4P3/8/8/8/8/k7/4K3 w - - 0 1',
	dests: moves('e7e8q e7e8r e7e8b e7e8n e1d1 e1d2 e1e2 e1f1 e1f2')
};

/** 1. e4 f6 2. Qh5+: black is in check and g6 is the only move. */
export const CHECK = {
	fen: 'rnbqkbnr/ppppp1pp/5p2/7Q/4P3/8/PPPP1PPP/RNB1KBNR b KQkq - 1 2',
	dests: moves('g7g6'),
	lastMove: { from: 'd1', to: 'h5' }
};

/** 1. e4 e5 2. Nf3, a position to annotate with arrows. */
export const OPEN_GAME = {
	fen: 'rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 1 2',
	dests: moves(
		'a7a6 a7a5 b7b6 b7b5 c7c6 c7c5 d7d6 d7d5 f7f6 f7f5 g7g6 g7g5 h7h6 h7h5 b8a6 b8c6 g8e7 g8f6 g8h6 d8e7 d8f6 d8g5 d8h4 f8e7 f8d6 f8c5 f8b4 f8a3 e8e7'
	),
	lastMove: { from: 'g1', to: 'f3' }
};

/** 1. e4 d5: white can take on d5 or push to e5. */
export const CAPTURE = {
	fen: 'rnbqkbnr/ppp1pppp/8/3p4/4P3/8/PPPP1PPP/RNBQKBNR w KQkq d6 0 2',
	dests: moves(
		'e4e5 e4d5 a2a3 a2a4 b2b3 b2b4 c2c3 c2c4 d2d3 d2d4 f2f3 f2f4 g2g3 g2g4 h2h3 h2h4 b1a3 b1c3 g1e2 g1f3 g1h3 f1e2 f1d3 f1c4 f1b5 f1a6 d1e2 d1f3 d1g4 d1h5 e1e2'
	),
	lastMove: { from: 'd7', to: 'd5' }
};
