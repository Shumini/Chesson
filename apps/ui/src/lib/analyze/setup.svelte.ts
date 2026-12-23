/** A position that the player puts together (FR-ANA-02). Rust says whether it breaks a rule. */

import {
	commands,
	type CastlingDto as Castling,
	type DraftCheckDto_Serialize as DraftCheck,
	type DraftDto_Serialize as Draft,
	type ProblemDto as Problem
} from '#lib/bindings.ts';
import { boardOf, piecesFromFen, type Piece, type Square } from '#lib/chess/fen.ts';
import { messageOf } from '#lib/errors.ts';
import { m } from '#lib/paraglide/messages.js';

/** What a click on a square does: move the piece there, empty it, or put this piece on it. */
export type Tool = 'move' | 'remove' | Piece;

const PROBLEMS: Record<Problem, string> = {
	emptyBoard: m.setup_problem_empty_board(),
	noWhiteKing: m.setup_problem_no_white_king(),
	noBlackKing: m.setup_problem_no_black_king(),
	tooManyWhiteKings: m.setup_problem_too_many_white_kings(),
	tooManyBlackKings: m.setup_problem_too_many_black_kings(),
	pawnOnLastRank: m.setup_problem_pawn_on_last_rank(),
	wrongSideInCheck: m.setup_problem_wrong_side_in_check(),
	impossibleCheck: m.setup_problem_impossible_check(),
	tooManyPieces: m.setup_problem_too_many_pieces(),
	castling: m.setup_problem_castling(),
	enPassant: m.setup_problem_en_passant()
};

export const problemText = (problem: Problem): string => PROBLEMS[problem];

/** The castling rights in the order of a FEN. */
export const CASTLING = [
	['whiteShort', 'K', m.setup_white_short()],
	['whiteLong', 'Q', m.setup_white_long()],
	['blackShort', 'k', m.setup_black_short()],
	['blackLong', 'q', m.setup_black_long()]
] as const;

export const START = 'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1';
const NO_CASTLING: Castling = { whiteShort: false, whiteLong: false, blackShort: false, blackLong: false };
const EMPTY: Draft = {
	board: '8/8/8/8/8/8/8/8',
	isWhiteToMove: true,
	castling: NO_CASTLING,
	enPassant: null
};

function fenOf({ board, isWhiteToMove, castling, enPassant }: Draft): string {
	const rights = CASTLING.map(([right, letter]) => (castling[right] ? letter : '')).join('');
	return `${board} ${isWhiteToMove ? 'w' : 'b'} ${rights || '-'} ${enPassant ?? '-'} 0 1`;
}

export class Setup {
	draft = $state.raw<Draft>(EMPTY);
	tool = $state.raw<Tool>('move');
	/** Why the position could not be read or checked. */
	error = $state<string | null>(null);

	#checked = $state.raw<{ draft: Draft; answer: DraftCheck } | null>(null);

	readonly pieces = $derived(piecesFromFen(this.draft.board));
	/** The rules that the position breaks. The earlier ones stay until the answer about a change is there. */
	readonly problems = $derived(this.#checked?.answer.problems ?? []);
	/** The rights that the pieces allow. Rust leaves the others out, and they are back if the king is. */
	readonly castling = $derived(this.#checked?.answer.castling ?? NO_CASTLING);
	/** The squares on which a pawn can be taken en passant. */
	readonly enPassant = $derived(this.#checked?.answer.enPassant ?? []);
	/** The position, once it is known to break no rule. */
	readonly legal = $derived(this.#checked?.draft === this.draft ? this.#checked.answer.fen : null);
	/** The position as text, whether it is legal or not. */
	readonly fen = $derived(this.legal ?? fenOf(this.draft));

	change = async (part: Partial<Draft>): Promise<void> => {
		const draft = (this.draft = { ...this.draft, ...part });
		try {
			const answer = await commands.checkPosition(draft);
			if (draft !== this.draft) return;
			this.error = null;
			this.#checked = { draft, answer };
		} catch (e) {
			this.error = messageOf(e);
		}
	};

	/** Shows the position of a FEN, also an illegal one. Leaves the board as it is if this is none. */
	read = async (fen: string): Promise<void> => {
		try {
			await this.change(await commands.readPosition(fen));
		} catch {
			this.error = m.setup_unreadable();
		}
	};

	put = (square: Square, piece: Piece | null): void => {
		const pieces = new Map(this.pieces);
		if (piece) pieces.set(square, piece);
		else pieces.delete(square);
		void this.change({ board: boardOf(pieces) });
	};

	move = (from: Square, to: Square): void => {
		const pieces = new Map(this.pieces);
		const piece = pieces.get(from);
		if (!piece || from === to) return;
		pieces.delete(from);
		pieces.set(to, piece);
		void this.change({ board: boardOf(pieces) });
	};

	clear = (): void => void this.change(EMPTY);
}
