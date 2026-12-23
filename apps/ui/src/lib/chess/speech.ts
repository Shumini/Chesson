/**
 * Spoken forms of chess notation for screen readers. Presentation only: the SAN itself comes from Rust.
 * Screen readers read raw SAN letter by letter ("N x e 5 plus"), so moves are announced as words.
 */

import { m } from '#lib/paraglide/messages.js';

const PIECE_WORDS: Record<string, string> = {
	K: m.piece_king(),
	Q: m.piece_queen(),
	R: m.piece_rook(),
	B: m.piece_bishop(),
	N: m.piece_knight()
};

const PIECE_MOVE = /^([KQRBN])([a-h]?[1-8]?)(x?)([a-h][1-8])([+#]?)$/;
const PAWN_MOVE = /^(?:([a-h])x)?([a-h][1-8])(?:=([QRBN]))?([+#]?)$/;
const CASTLE = /^(O-O(?:-O)?)([+#]?)$/;

/** Says that the move gives check or checkmate. */
function marked(move: string, mark: string | undefined): string {
	if (mark === '#') return m.speech_checkmate({ move });
	return mark === '+' ? m.speech_check({ move }) : move;
}

/** "Nxe5+" becomes "knight takes e5, check"; text that is not SAN comes back unchanged. */
export function sanToSpeech(san: string): string {
	const text = san.trim();

	const castle = CASTLE.exec(text);
	if (castle) {
		return marked(castle[1] === 'O-O' ? m.speech_short_castle() : m.speech_long_castle(), castle[2]);
	}

	const piece = PIECE_MOVE.exec(text);
	if (piece) {
		const [, role = '', origin, capture, square = '', mark] = piece;
		const word = PIECE_WORDS[role]!;
		const mover = origin ? m.speech_piece_from({ piece: word, origin }) : word;
		const move = capture
			? m.speech_takes({ piece: mover, square })
			: m.speech_moves({ piece: mover, square });
		return marked(move, mark);
	}

	const pawn = PAWN_MOVE.exec(text);
	if (pawn) {
		const [, fromFile, square = '', promotion, mark] = pawn;
		const move = fromFile ? m.speech_takes({ piece: fromFile, square }) : square;
		return marked(promotion ? m.speech_promotes({ move, piece: PIECE_WORDS[promotion]! }) : move, mark);
	}

	return san;
}
