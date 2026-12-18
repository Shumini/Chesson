// Spoken text is English only until Paraglide is set up: https://github.com/Shumini/Chesson/issues/26
/**
 * Spoken forms of chess notation for screen readers. Presentation only: the SAN itself comes from Rust.
 * Screen readers read raw SAN letter by letter ("N x e 5 plus"), so moves are announced as words.
 */

const PIECE_WORDS: Record<string, string> = {
	K: 'king',
	Q: 'queen',
	R: 'rook',
	B: 'bishop',
	N: 'knight'
};

const PIECE_MOVE = /^([KQRBN])([a-h]?[1-8]?)(x?)([a-h][1-8])([+#]?)$/;
const PAWN_MOVE = /^(?:([a-h])x)?([a-h][1-8])(?:=([QRBN]))?([+#]?)$/;
const CASTLE = /^(O-O(?:-O)?)([+#]?)$/;

function suffix(mark: string | undefined): string {
	if (mark === '#') return ', checkmate';
	if (mark === '+') return ', check';
	return '';
}

/** "Nxe5+" becomes "knight takes e5, check"; text that is not SAN comes back unchanged. */
export function sanToSpeech(san: string): string {
	const text = san.trim();

	const castle = CASTLE.exec(text);
	if (castle) return `${castle[1] === 'O-O' ? 'short castle' : 'long castle'}${suffix(castle[2])}`;

	const piece = PIECE_MOVE.exec(text);
	if (piece) {
		const [, role = '', origin, capture, target, mark] = piece;
		const words = [PIECE_WORDS[role], origin, capture ? 'takes' : '', target].filter(Boolean);
		return `${words.join(' ')}${suffix(mark)}`;
	}

	const pawn = PAWN_MOVE.exec(text);
	if (pawn) {
		const [, fromFile, target, promotion, mark] = pawn;
		const move = fromFile ? `${fromFile} takes ${target}` : target;
		const promotes = promotion ? `, promotes to ${PIECE_WORDS[promotion]}` : '';
		return `${move}${promotes}${suffix(mark)}`;
	}

	return san;
}
