import { describe, expect, it } from 'vitest';
import { describeByPiece, describeByRank, describeTurn } from './describe.ts';
import { piecesFromFen, type Role } from './fen.ts';

/** From openings, middlegames, endgames and positions with promoted pieces. */
const POSITIONS = [
	'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1',
	'rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 1 2',
	'r1bqkbnr/pppp1ppp/2n5/1B2p3/4P3/5N2/PPPP1PPP/RNBQK2R b KQkq - 3 3',
	'rnbqkb1r/pp2pppp/3p1n2/8/3NP3/2N5/PPP2PPP/R1BQKB1R b KQkq - 1 5',
	'rnbq1rk1/ppp1ppbp/3p1np1/8/2PPP3/2N2N2/PP2BPPP/R1BQK2R b KQ - 2 6',
	'r1bq1rk1/pp2bppp/2n1pn2/3p4/3P4/2NBPN2/PP3PPP/R1BQ1RK1 w - - 0 10',
	'2rq1rk1/pb1nbppp/1p2pn2/3p4/3P1B2/2NBPN2/PP2QPPP/2R2RK1 w - - 4 13',
	'r2q1rk1/1b1nbppp/p2ppn2/1p6/3NPP2/1BN1B3/PPP1Q1PP/R4RK1 w - - 0 13',
	'4rrk1/pp1n3p/3q2pQ/2p1pb2/2PP4/2P3N1/P2B2PP/4RRK1 b - - 7 19',
	'r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1',
	'8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1',
	'r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1',
	'rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8',
	'8/8/8/8/8/4k3/4p3/4K3 w - - 0 1',
	'8/5k2/8/8/3Q4/8/1K6/8 w - - 0 1',
	'8/8/4k3/8/2p5/8/B2P1K2/8 w - - 0 1',
	'QQQ5/8/8/8/3k4/8/8/K6q b - - 0 60',
	'7k/8/8/8/8/8/8/RNBQKBNR w - - 0 1',
	'3r2k1/5ppp/8/8/8/8/5PPP/3R2K1 b - - 0 30',
	'6k1/5p2/6p1/8/7p/8/6PP/6K1 b - - 0 40'
];

const ROLES: Record<string, Role> = {
	king: 'K',
	queen: 'Q',
	rook: 'R',
	bishop: 'B',
	knight: 'N',
	pawn: 'P'
};

/** The pieces that the sentences name, as `wKg1`, in their order. */
const named = (sentences: string[]): string[] =>
	sentences.flatMap((sentence) => {
		const color = sentence.startsWith('White') ? 'w' : 'b';
		let role = '';
		return Array.from(sentence.matchAll(/(king|queen|rook|bishop|knight|pawn)|\b([a-h][1-8])\b/g)).flatMap(
			([, piece, square]) => {
				if (piece) role = ROLES[piece]!;
				return square ? [`${color}${role}${square}`] : [];
			}
		);
	});

// Verifies: FR-ACC-04
describe('a position in words', () => {
	it.each(POSITIONS)('names every piece of %s once, White first', (fen) => {
		const pieces = Array.from(piecesFromFen(fen), ([square, { color, role }]) => color + role + square);
		for (const names of [named(describeByPiece(fen)), named(describeByRank(fen))]) {
			expect(names.toSorted()).toEqual(pieces.toSorted());
			expect(names.join('')).not.toMatch(/b[KQRBNP].*w[KQRBNP]/);
		}
	});

	it('reads as a player would say it', () => {
		const fen = '3r2k1/5ppp/8/8/8/8/5PPP/3R2K1 b - - 0 30';
		expect(describeByPiece(fen)).toEqual([
			'White: king on g1, rook on d1, pawns on f2, g2, and h2.',
			'Black: king on g8, rook on d8, pawns on f7, g7, and h7.'
		]);
		expect(describeByRank(fen)).toEqual([
			'White, rank 1: rook on d1, king on g1.',
			'White, rank 2: pawn on f2, pawn on g2, pawn on h2.',
			'Black, rank 8: rook on d8, king on g8.',
			'Black, rank 7: pawn on f7, pawn on g7, pawn on h7.'
		]);
		expect(describeTurn(fen)).toBe('Black to move.');
	});
});
