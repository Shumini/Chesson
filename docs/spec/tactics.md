# Tactics and explanations

What Chesson calls a fork, a pin and so on (FR-REV-21), and what it says about a mistake (FR-REV-07). The code is in
`crates/chess-core/src/tactics.rs` and `crates/analysis/src/explain.rs`. Reviews are stored with the tactics in them, so
a change of these rules bumps `SCORING_VERSION` like a change of [`scoring.md`](scoring.md).

## Words

- **Worth:** pawn 1, knight and bishop 3, rook 5, queen 9. A king is worth more than everything.
- **To win something by taking:** both sides go on taking on that square, the least valuable piece first, for as long as
  it pays off. A piece that is pinned to its king takes only along the pin.
- **Safe:** the other side wins nothing by taking the piece. A piece that can't be taken because of a check is safe too.
- **Piece:** in this document anything but a pawn. Pawns fork, but nobody forks pawns.

## The tactics of a move

A tactic belongs to the move that brings it about. What was there before the move doesn't count. The engine's line from
there on shows what a skewer or a discovered attack wins.

| Motif | What the move does |
| --- | --- |
| Fork | The piece that moved is safe and attacks two or more pieces. It would win something by taking each of them; a king always counts. It didn't attack all of them from where it came. |
| Pin | A bishop, rook or queen aims at a piece that has the king behind it, or a piece worth more than both the pinned and the pinning one, which would fall. The pinning piece is safe, or worth less than the one that it holds to the king. |
| Pin, made use of | The piece was pinned to its king before. The move attacks it and would win something by taking it, or goes where only that piece could have taken something. |
| Skewer | A bishop, rook or queen aims at a piece or the king, with something behind it that is worth no more, perhaps a pawn. In the engine's line the one in front leaves, and with its next move the bishop, rook or queen takes the one behind. |
| Discovered attack | The piece that moved has cleared the line of another one, which now attacks a piece. It would win something by taking it, or takes it with its next move in the engine's line. |
| Hanging piece | The move takes a piece that nothing covers. A king covers nothing that is attacked twice. |
| Mate threat | The move gives no check, and if the other side passed, it would be mate in one. There was no mate in one before. |

At checkmate only a hanging piece and the use of a pin count: nothing else that the last move attacks matters any more.

## Found, missed, allowed

Each record has the motif, the piece that does it, its targets, their squares, the side and what became of it:

- **Found:** the move was no Inaccuracy, Mistake, Miss or Blunder, and brings the tactic about.
- **Missed:** the move was one, the engine's best move brings the tactic about, and its line wins what the
  tactic aims at.
- **Allowed:** the move was one, and the same holds for the engine's answer to it.

To take back what has just taken a piece of the same worth is not a hanging piece. A mate threat also counts when it
wins nothing, if the engine mates by force.

## What a line wins

The engine's best line is played out for both the best move and the one that was played, and the pieces that were taken
are compared. A piece for one of the same worth is a trade and falls out. Captures one after another at the end of a
line count only if the last one can't be answered by taking back with a profit.

Both lines end early where the side that would lose something gives up a piece or a pawn that was not in
danger, and has no check to answer. That is its choice, for an attack or for something else, and nothing that is won by
force.

What is left has a name: a piece, a better piece for a worse one (such as a rook for a knight), pawns, a promotion, or
"material" for everything else. A pawn that promotes and is taken after that counts as a pawn. What falls in both lines
is left out: it is not what sets the two moves apart. If the other side has won at least as much in the last 4
half-moves, it is won back, unless the move just takes a hanging piece.

A line can win a piece that the engine thinks little of, because the other side gets something else for it. So a win is
named only if the move cost at least 0.35 for each pawn that it is worth.

The win also has to last. When the whole line is over, gifts included, and both sides have gone on taking where the last
move took something for as long as it pays off, its side must still be ahead of where the line began. If it isn't,
nothing was won. If less than two thirds is left, the win is called "material", unless it is won back. Of several pawns,
only those that are left count.

## The explanation

The first of these that is true is what the review says about an Inaccuracy, a Mistake, a Miss or a Blunder:

1. The move stalemates.
2. The other side mates now. If the same move threatened to mate at once before, the player overlooked it.
3. The player could have mated, and can't any more, or only in more moves.
4. The best move would have won something that the one that was played doesn't.
5. The answer of the other side wins something that it could not have won after the best move.
6. Nothing of this: then how the player stood before and how they stand now, and the engine's answer.

Of 4 and 5 the one that is worth more is told, and 5 if they are equal. The tactic is named with it if what the line
wins is one of its targets, or if it threatens mate. Without a tactic, a piece that is won is named with its square, as
long as no other piece of the same worth is traded in the line.

The review says 6 in the words that players use, never as a percentage. The chance to win decides on the word, always by
the curve of the graph:

| Chance to win | About, in pawns | Word |
| --- | --- | --- |
| 75% or more | 3 ahead | winning |
| 57% or more | 0.8 ahead | better |
| more than 43% | less than 0.8 either way | equal |
| more than 25% | 0.8 behind | worse |
| 25% or less | 3 behind | losing |

If the word changes, the sentence names both: "Gives the advantage away: the game is about equal now." If it doesn't, the move
only made things a little harder, and the sentence says that. So no sentence says more than the engine's lines and the
board show.

The page makes the sentences, in the language of the app: `apps/ui/src/lib/review/explain.ts`. It takes the moves from
the engine's lines.

## How well it works

Measured on the 1,967 puzzles of
[`crates/analysis/tests/explanations`](../../crates/analysis/tests/explanations/README.md), which is TD-7:

| Motif | Positions with it | Precision | Recall |
| --- | --- | --- | --- |
| Fork | 157 | 92.3% | 98.7% |
| Pin | 116 | 93.9% | 92.2% |
| Hanging piece | 301 | 93.8% | 100% |
| Mate threat | 64 | 100% | 100% |
| Skewer | 123 | 97.6% | 97.6% |
| Discovered attack | 178 | 93.8% | 93.3% |

FR-REV-21 asks for 90% on each, and a test fails below that. What is still overlooked are mostly discovered attacks that
work only once the other side has taken back, or that threaten a pawn with mate.

A second test plays 400 random games, and every claim of every explanation there and in the puzzles is checked against
the board and the engine's lines, by code that shares nothing with the rules above but the worth of the pieces.
