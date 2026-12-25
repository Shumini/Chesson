import { expect, it } from 'vitest';
import type { GainDto_Serialize as Gain, MotifDto, PlacedDto } from '#lib/bindings.ts';
import { sanToSpeech } from '#lib/chess/speech.ts';
import { explain, inShort, isAboutBest, type Explanation, type Situation } from './explain.ts';

const HERE: Situation = { best: 'Bg5', answer: 'Ne7+' };
const say = (explanation: Explanation, situation: Partial<Situation> = {}) =>
	explain(explanation, { ...HERE, ...situation }, (san) => san);

const piece = (text: string) => ({ role: text[0], square: text.slice(1) }) as PlacedDto;
const KNIGHT: Gain = { kind: 'piece', role: 'n', square: null };

/** A tactic, with its pieces as in `nd5`: the piece that does it, then those that it's about. */
const tactic = (
	kind: 'allows' | 'misses',
	motif: MotifDto,
	[by, ...targets]: [string, ...string[]],
	gain: Gain = KNIGHT,
	isNew = true
): Explanation => ({ kind, tactic: { motif, by: piece(by), targets: targets.map(piece), isNew }, gain });

const plain = (kind: 'allows' | 'misses', gain: Gain): Explanation => ({ kind, tactic: null, gain });

// Verifies: FR-REV-07
it.each<[Explanation, Partial<Situation>, string, string]>([
	[
		{ kind: 'allowsMate', moves: 1, wasThreatened: false },
		{ answer: 'Qh7#' },
		'Allows mate with Qh7#.',
		'Allows mate'
	],
	[
		{ kind: 'allowsMate', moves: 3, wasThreatened: false },
		{ answer: 'Qh7+' },
		'Allows mate in 3, starting with Qh7+.',
		'Allows mate in 3'
	],
	[
		{ kind: 'allowsMate', moves: 1, wasThreatened: true },
		{ answer: 'Qh7#' },
		'Overlooks the threat of mate with Qh7#.',
		'Allows mate'
	],
	[{ kind: 'missesMate', moves: 1 }, { best: 'Rd8#' }, 'Misses mate with Rd8#.', 'Misses mate'],
	[
		{ kind: 'missesMate', moves: 4 },
		{ best: 'Rd8+' },
		'Misses mate in 4, starting with Rd8+.',
		'Misses mate in 4'
	],
	[
		{ kind: 'stalemates' },
		{ answer: null },
		'Leaves the other side without a legal move, so the game is a draw.',
		'Stalemate'
	],
	[
		tactic('allows', 'fork', ['ne7', 'kg8', 'rc8'], { kind: 'piece', role: 'r', square: null }),
		{},
		'Allows Ne7+, which forks the king and the rook and wins the rook.',
		'Allows a fork'
	],
	[
		tactic('misses', 'fork', ['bg5', 'rd8', 'rh6'], { kind: 'trade', pieces: 'rookForBishop' }),
		{},
		'Misses Bg5, which forks the rook on d8 and the rook on h6 and wins the rook for a bishop.',
		'Misses a fork'
	],
	[
		tactic('allows', 'pin', ['bb4', 'nc3', 'ke1']),
		{ answer: 'Bb4' },
		'Allows Bb4, which pins the knight on c3 to the king and wins the knight.',
		'Allows a pin'
	],
	[
		tactic('misses', 'pin', ['bg5', 'nf6', 'qd8']),
		{},
		'Misses Bg5, which pins the knight on f6 to the queen and wins the knight.',
		'Misses a pin'
	],
	[
		tactic('allows', 'pin', ['bb4', 'nc3', 'ke1'], KNIGHT, false),
		{ answer: 'd4' },
		'Allows d4, which uses the pin of the knight on c3 to the king and wins the knight.',
		'Allows a pin'
	],
	[
		tactic('misses', 'pin', ['bb5', 'nc6', 'ke8'], KNIGHT, false),
		{ best: 'd5' },
		'Misses d5, which uses the pin of the knight on c6 to the king and wins the knight.',
		'Misses a pin'
	],
	[
		tactic('allows', 'pin', ['bb4', 'nc3', 'ke1']),
		{ answer: 'c5' },
		'Allows c5, which lets the bishop on b4 pin the knight on c3 to the king and wins the knight.',
		'Allows a pin'
	],
	[
		tactic('misses', 'pin', ['rd1', 'nd7', 'kd8']),
		{ best: 'O-O-O' },
		'Misses O-O-O, which lets the rook on d1 pin the knight on d7 to the king and wins the knight.',
		'Misses a pin'
	],
	[
		tactic('allows', 'skewer', ['re1', 'ke4', 'qe8'], { kind: 'piece', role: 'q', square: null }),
		{ answer: 'Re1+' },
		'Allows Re1+, which skewers the king and the queen and wins the queen.',
		'Allows a skewer'
	],
	[
		tactic('misses', 'skewer', ['bg5', 'qe7', 'rd8'], { kind: 'piece', role: 'r', square: null }),
		{},
		'Misses Bg5, which skewers the queen and the rook and wins the rook.',
		'Misses a skewer'
	],
	[
		tactic('allows', 'skewer', ['rd8', 'kd4', 'qd1'], { kind: 'piece', role: 'q', square: null }),
		{ answer: 'O-O-O+' },
		'Allows O-O-O+, which lets the rook on d8 skewer the king and the queen and wins the queen.',
		'Allows a skewer'
	],
	[
		tactic('misses', 'skewer', ['rd1', 'kd5', 'qd8'], { kind: 'piece', role: 'q', square: null }),
		{ best: 'O-O-O+' },
		'Misses O-O-O+, which lets the rook on d1 skewer the king and the queen and wins the queen.',
		'Misses a skewer'
	],
	[
		tactic('allows', 'discoveredAttack', ['be6', 'qc4'], { kind: 'material' }),
		{ answer: 'Nxe3' },
		'Allows Nxe3, a discovered attack on the queen by the bishop on e6 that wins material.',
		'Allows a discovered attack'
	],
	[
		tactic('misses', 'discoveredAttack', ['bd3', 'qh7'], { kind: 'piece', role: 'q', square: null }),
		{ best: 'Ng5' },
		'Misses Ng5, a discovered attack on the queen by the bishop on d3 that wins the queen.',
		'Misses a discovered attack'
	],
	[
		tactic('allows', 'mateThreat', ['qh4', 'ke1'], { kind: 'pawns', count: 1 }),
		{ answer: 'Qh4' },
		'Allows Qh4, which threatens mate and wins a pawn.',
		'Allows a mate threat'
	],
	[
		tactic('misses', 'mateThreat', ['qh5', 'kg8'], { kind: 'pawns', count: 2 }),
		{ best: 'Qh5' },
		'Misses Qh5, which threatens mate and wins 2 pawns.',
		'Misses a mate threat'
	],
	[
		tactic('allows', 'hangingPiece', ['bg4', 'ng4']),
		{ answer: 'Bxg4' },
		'Leaves the knight on g4 without enough protection, so that it can be taken with Bxg4.',
		'Loses the knight'
	],
	[
		tactic('misses', 'hangingPiece', ['be5', 'ne5']),
		{ best: 'Bxe5' },
		'Misses that the knight on e5 has too little protection and can be taken with Bxe5.',
		'Could have won the knight'
	],
	[
		plain('allows', { kind: 'promotion' }),
		{ answer: 'h6' },
		'Lets a pawn promote, beginning with h6.',
		'Lets a pawn promote'
	],
	[
		// The promotion is what counts, not the tactic on the way to it.
		tactic('misses', 'fork', ['ph7', 'kg8', 'rg8'], { kind: 'promotion' }),
		{ best: 'h7' },
		'Misses the promotion of a pawn, beginning with h7.',
		'Misses a promotion'
	],
	[
		plain('allows', { kind: 'trade', pieces: 'queenForRook' }),
		{},
		'Allows Ne7+, which wins the queen for a rook.',
		'Loses the queen for a rook'
	],
	[
		plain('allows', { kind: 'piece', role: 'n', square: 'h4' }),
		{ answer: 'Ne4' },
		'Allows Ne4, which wins the knight on h4.',
		'Loses the knight'
	],
	[
		plain('misses', { kind: 'piece', role: 'r', square: null }),
		{},
		'Misses Bg5, which wins the rook.',
		'Could have won the rook'
	],
	[
		plain('misses', { kind: 'pawns', count: 1 }),
		{},
		'Misses Bg5, which wins a pawn.',
		'Could have won a pawn'
	],
	[
		plain('allows', { kind: 'back' }),
		{},
		'Allows Ne7+, which wins back the lost material.',
		'Gives the material back'
	],
	[
		plain('misses', { kind: 'back' }),
		{},
		'Misses Bg5, which wins back the lost material.',
		'Could have won back material'
	],
	[
		{ kind: 'weakens', was: 'winning', is: 'equal' },
		{},
		'Gives a won position away: the game is about equal now. The best answer is Ne7+.',
		'Gives a win away'
	],
	[
		{ kind: 'weakens', was: 'better', is: 'better' },
		{ answer: null },
		'Gives away a part of the advantage.',
		'Lets the lead shrink'
	]
])('says what was wrong: %j', (explanation, situation, sentence, short) => {
	expect(say(explanation, situation)).toBe(sentence);
	expect(inShort(explanation)).toBe(short);
});

// Verifies: FR-REV-07
it('says in chess words how a player stands, never in percent', () => {
	const standings = ['winning', 'better', 'equal', 'worse', 'losing'] as const;
	const pairs = standings.flatMap((was, i) => standings.slice(i).map((is) => ({ was, is })));
	const sentences = pairs.map((pair) => say({ kind: 'weakens', ...pair }, { answer: null }));
	expect(new Set(sentences).size).toBe(pairs.length);
	for (const pair of pairs) {
		const texts = [say({ kind: 'weakens', ...pair }), inShort({ kind: 'weakens', ...pair })];
		for (const text of texts) expect(text).not.toMatch(/%|explain_/);
	}
});

// Verifies: FR-REV-07
it('has a name for every trade that is told', () => {
	const trades = [
		['queenForRook', 'the queen for a rook'],
		['queenForBishop', 'the queen for a bishop'],
		['queenForKnight', 'the queen for a knight'],
		['rookForBishop', 'the rook for a bishop'],
		['rookForKnight', 'the rook for a knight']
	] as const;
	for (const [pieces, text] of trades) {
		expect(say(plain('allows', { kind: 'trade', pieces }))).toBe(`Allows Ne7+, which wins ${text}.`);
	}
});

// Verifies: FR-ACC-03
it('has moves that a screen reader can say', () => {
	const explanation = tactic('allows', 'hangingPiece', ['bg4', 'ng4']);
	expect(explain(explanation, { ...HERE, answer: 'Bxg4+' }, sanToSpeech)).toBe(
		'Leaves the knight on g4 without enough protection, so that it can be taken with bishop takes g4, check.'
	);
});

// Verifies: FR-REV-07
it.each<[string, Explanation, boolean]>([
	['misses', plain('misses', KNIGHT), true],
	['misses a mate', { kind: 'missesMate', moves: 2 }, true],
	['allows', plain('allows', KNIGHT), false],
	['allows a mate', { kind: 'allowsMate', moves: 2, wasThreatened: false }, false]
])('names the better move itself: %s', (_, explanation, isNamed) => {
	expect(isAboutBest(explanation)).toBe(isNamed);
	// Both moves can be written the same.
	const situation = { best: 'Qxd5', answer: 'Nf3' };
	expect(say(explanation, situation).includes('Qxd5')).toBe(isNamed);
});
