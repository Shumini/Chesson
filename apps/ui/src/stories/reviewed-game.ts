/** A real game with its review, for the stories and tests of the review screen. In the app both come from Rust. */

import type {
	GameDto_Serialize as Game,
	ExplanationDto_Serialize as Explanation,
	LabelDto as Label,
	ReviewDto_Serialize as Report,
	ScoreDto as Score,
	StudyDto_Serialize as Study
} from '#lib/bindings.ts';
import { study } from './studies.ts';

/**
 * One position a line: the move, its UCI, the position after it, the score, White's chance to win, the label with the
 * accuracy and the best move, then up to three lines with their scores. `#` stands before a mate.
 */
const POSITIONS = `
- | - | rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1 | 29 | 52.7 | - | e2e4 29 e4 e5 Nf3 Nc6 d4 exd4 | d2d4 23 d4 d5 Nf3 Nf6 c4 e6 | g1f3 18 Nf3 d5 d4 e6 c4 Nf6
d4 | d2d4 | rnbqkbnr/pppppppp/8/8/3P4/8/PPP1PPPP/RNBQKBNR b KQkq - 0 1 | 19 | 51.7 | excellent 96 e2e4 | d7d5 19 d5 c4 e6 Nf3 Nf6 Nc3 | g8f6 23 Nf6 c4 e6 Nf3 d5 Nc3 | e7e6 23 e6 e4 d5 e5 c5 c3
Nf6 | g8f6 | rnbqkb1r/pppppppp/5n2/8/3P4/8/PPP1PPPP/RNBQKBNR w KQkq - 1 2 | 23 | 52.1 | excellent 98 d7d5 | g1f3 23 Nf3 e6 c4 b6 e3 Bb7 | c2c4 23 c4 e6 Nf3 b6 e3 Bb7 | c1f4 15 Bf4 d5 e3 c5 Nf3 e6
c4 | c2c4 | rnbqkb1r/pppppppp/5n2/8/2PP4/8/PP2PPPP/RNBQKBNR b KQkq - 0 2 | 25 | 52.3 | best 100 g1f3 | e7e6 25 e6 Nf3 d5 Nc3 c5 cxd5 | c7c6 31 c6 Nc3 d5 e3 e6 | g7g6 34 g6 Nf3 Bg7 Nc3 d5 cxd5
g6 | g7g6 | rnbqkb1r/pppppp1p/5np1/8/2PP4/8/PP2PPPP/RNBQKBNR w KQkq - 0 3 | 36 | 53.3 | excellent 96 e7e6 | g1f3 36 Nf3 Bg7 Nc3 d5 cxd5 Nxd5 | b1c3 33 Nc3 d5 Nf3 Bg7 Qa4+ Bd7 | e2e3 22 e3 d6 Nc3 e5 dxe5 dxe5
Nf3 | g1f3 | rnbqkb1r/pppppp1p/5np1/8/2PP4/5N2/PP2PPPP/RNBQKB1R b KQkq - 1 3 | 36 | 53.3 | best 100 g1f3 | f8g7 36 Bg7 Nc3 d5 Qb3 dxc4 Qxc4 | c7c6 50 c6 Nc3 d5 cxd5 cxd5 Bf4 | d7d5 77 d5 cxd5 Bg7 Qa4+ c6 dxc6
Bg7 | f8g7 | rnbqk2r/ppppppbp/5np1/8/2PP4/5N2/PP2PPPP/RNBQKB1R w KQkq - 2 4 | 36 | 53.3 | best 100 f8g7 | b1c3 36 Nc3 d5 Qb3 dxc4 Qxc4 Be6 | g2g3 13 g3 c6 b3 a5 Bg2 a4 | e2e3 9 e3 O-O Nc3 d5 cxd5 Nxd5
Nc3 | b1c3 | rnbqk2r/ppppppbp/5np1/8/2PP4/2N2N2/PP2PPPP/R1BQKB1R b KQkq - 3 4 | 36 | 53.3 | best 100 b1c3 | d7d5 36 d5 Qb3 dxc4 Qxc4 Na6 e4 | d7d6 40 d6 e4 O-O Be2 e5 O-O | e8g8 51 O-O e4 d6 Be2 e5 O-O
d5 | d7d5 | rnbqk2r/ppp1ppbp/5np1/3p4/2PP4/2N2N2/PP2PPPP/R1BQKB1R w KQkq - 0 5 | 40 | 53.7 | best 98 d7d5 | c4d5 40 cxd5 Nxd5 e4 Nxc3 bxc3 c5 | d1b3 23 Qb3 dxc4 Qxc4 O-O e4 a6 | e2e3 16 e3 O-O Qb3 c6 Bd2 Re8
Qa4+ | d1a4 | rnbqk2r/ppp1ppbp/5np1/3p4/Q1PP4/2N2N2/PP2PPPP/R1B1KB1R b KQkq - 1 5 | 29 | 52.7 | excellent 96 c4d5 | c8d7 29 Bd7 Qb3 dxc4 Qxc4 Bc6 Bf4 | c7c6 46 c6 cxd5 Nxd5 e4 Nxc3 bxc3 | b8c6 58 Nc6 Bf4 O-O Rd1 e6 e3
Nc6 | b8c6 | r1bqk2r/ppp1ppbp/2n2np1/3p4/Q1PP4/2N2N2/PP2PPPP/R1B1KB1R w KQkq - 2 6 | 54 | 55.0 | excellent 90 c8d7 | c1f4 54 Bf4 dxc4 e3 Nd7 Bxc4 O-O | e2e3 32 e3 O-O Be2 dxc4 O-O a6 | c1g5 29 Bg5 Ne4 cxd5 Nxc3 bxc3 Qxd5
Bg5 | c1g5 | r1bqk2r/ppp1ppbp/2n2np1/3p2B1/Q1PP4/2N2N2/PP2PPPP/R3KB1R b KQkq - 3 6 | 20 | 51.8 | good 87 c1f4 | f6e4 20 Ne4 cxd5 Nxc3 bxc3 Qxd5 e3 | d5c4 36 dxc4 e3 Nd5 Nxd5 Qxd5 Bxc4 | e8g8 44 O-O Bxf6 exf6 Nxd5 Bd7 Qa3
dxc4 | d5c4 | r1bqk2r/ppp1ppbp/2n2np1/6B1/Q1pP4/2N2N2/PP2PPPP/R3KB1R w KQkq - 0 7 | 48 | 54.4 | good 89 f6e4 | e2e3 48 e3 Nd5 Nxd5 Qxd5 Bxc4 Qa5+ | e1c1 17 O-O-O O-O Qxc4 Na5 Qb4 c6 | g5f6 13 Bxf6 Bxf6 Qxc4 O-O Rd1 Bd7
Rd1 | a1d1 | r1bqk2r/ppp1ppbp/2n2np1/6B1/Q1pP4/2N2N2/PP2PPPP/3RKB1R b Kkq - 1 7 | -11 | 49.0 | good 78 e2e3 | f6d5 -11 Nd5 Qxc4 Be6 Qd3 h6 Bc1 | f6d7 33 Nd7 Qxc4 O-O e3 Nb6 Qb3 | e8g8 47 O-O Qxc4 Nd7 e3 Nb6 Qb3
Nd5 | f6d5 | r1bqk2r/ppp1ppbp/2n3p1/3n2B1/Q1pP4/2N2N2/PP2PPPP/3RKB1R w Kkq - 2 8 | -21 | 48.1 | best 100 f6d5 | a4c4 -21 Qxc4 Be6 Qd3 O-O Qb1 h6 | a4b5 -25 Qb5 Nb6 Bf4 O-O e3 Be6 | e2e3 -50 e3 Nb6 Qc2 Nb4 Qd2 Bf5
h4 | h2h4 | r1bqk2r/ppp1ppbp/2n3p1/3n2B1/Q1pP3P/2N2N2/PP2PPP1/3RKB1R b Kkq - 0 8 | -146 | 36.9 | inaccuracy 60 a4c4 | h7h6 -146 h6 Bd2 Nb6 Qc2 Bg4 e3 | d5c3 -90 Nxc3 bxc3 Qd5 e4 Qxe4+ Be2 | c8e6 -52 Be6 Qxc4 h6 Bc1 Nxc3 Qxc3
f6 | f7f6 | r1bqk2r/ppp1p1bp/2n2pp1/3n2B1/Q1pP3P/2N2N2/PP2PPP1/3RKB1R w Kkq - 0 9 | -24 | 47.8 | inaccuracy 61 h7h6 | g5c1 -24 Bc1 Nb6 Qc2 Bg4 d5 Nb4 | g5d2 -60 Bd2 Nb6 Qc2 Bg4 Qc1 Qd7 | g5f4 -98 Bf4 Nxf4 d5 Nxd5 Nxd5 Bd7
Qxc4 | a4c4 | r1bqk2r/ppp1p1bp/2n2pp1/3n2B1/2QP3P/2N2N2/PP2PPP1/3RKB1R b Kkq - 0 9 | -151 | 36.4 | inaccuracy 60 g5c1 | d5c3 -151 Nxc3 bxc3 fxg5 Nxg5 e6 Nxe6 | d5b6 -151 Nb6 Qb3 fxg5 Nxg5 e6 Nxe6 | c8e6 2 Be6 Bc1 f5 Qd3 Qd6 e3
Be6 | c8e6 | r2qk2r/ppp1p1bp/2n1bpp1/3n2B1/2QP3P/2N2N2/PP2PPP1/3RKB1R w Kkq - 1 10 | -3 | 49.7 | mistake 55 d5c3 | g5c1 -3 Bc1 f5 Qa4 Qd6 a3 Nxc3 | g5f4 -18 Bf4 Nxf4 d5 Nxd5 Nxd5 Kf7 | h4h5 -106 h5 fxg5 hxg6 Qd7 Nxg5 O-O-O
Bc1 | g5c1 | r2qk2r/ppp1p1bp/2n1bpp1/3n4/2QP3P/2N2N2/PP2PPP1/2BRKB1R b Kkq - 2 10 | -5 | 49.5 | best 99 g5c1 | f6f5 -5 f5 Na4 Bg8 a3 Nb6 | d8d7 8 Qd7 Qa4 f5 g3 O-O-O h5 | d5c3 21 Nxc3 Qxc3 Qd5 h5 O-O-O h6
Qd7 | d8d7 | r3k2r/pppqp1bp/2n1bpp1/3n4/2QP3P/2N2N2/PP2PPP1/2BRKB1R w Kkq - 3 11 | 1 | 50.1 | excellent 98 f6f5 | c4b5 1 Qb5 f5 e3 O-O-O Be2 a6 | c4a4 -7 Qa4 f5 g3 Nxc3 bxc3 Qd5 | c4c5 -8 Qc5 f5 Ng5 Bg8 e4 fxe4
e3 | e2e3 | r3k2r/pppqp1bp/2n1bpp1/3n4/2QP3P/2N1PN2/PP3PP1/2BRKB1R b Kkq - 0 11 | -405 | 18.4 | blunder 23 c4b5 | d5e3 -405 Nxe3 Bxe3 Bxc4 Bxc4 O-O-O d5 | f6f5 -1 f5 Qa4 O-O-O Be2 Nb6 Qa3 | g6g5 -1 g5 Qe2 g4 Nd2 f5 g3
Nxe3 | d5e3 | r3k2r/pppqp1bp/2n1bpp1/8/2QP3P/2N1nN2/PP3PP1/2BRKB1R w Kkq - 0 12 | -358 | 21.1 | best 88 d5e3 | c1e3 -358 Bxe3 Bxc4 Bxc4 O-O-O d5 Ne5 | c4a4 -509 Qa4 Nxd1 Kxd1 a6 h5 Rd8 | f2e3 -543 fxe3 Bxc4 Bxc4 O-O-O Ne4 Qe8
Bxe3 | c1e3 | r3k2r/pppqp1bp/2n1bpp1/8/2QP3P/2N1BN2/PP3PP1/3RKB1R b Kkq - 0 12 | -401 | 18.6 | best 89 c1e3 | e6c4 -401 Bxc4 Bxc4 O-O-O O-O e6 Rfe1 | f6f5 684 f5 d5 O-O-O dxe6 Bxc3+ Nd2 | e8c8 684 O-O-O d5 f5 dxe6 Bxc3+ Nd2
Bxc4 | e6c4 | r3k2r/pppqp1bp/2n2pp1/8/2bP3P/2N1BN2/PP3PP1/3RKB1R w Kkq - 0 13 | -370 | 20.4 | best 92 e6c4 | f1c4 -370 Bxc4 O-O-O Ne4 e5 O-O Nxd4 | d4d5 -768 d5 Na5 h5 gxh5 Bxc4 Nxc4 | f3e5 -771 Ne5 fxe5 Bxc4 exd4 h5 dxe3
a3 | a2a3 | r3k2r/pppqp1bp/2n2pp1/8/2bP3P/P1N1BN2/1P3PP1/3RKB1R b Kkq - 0 13 | -845 | 4.3 | mistake 48 f1c4 | c4f1 -845 Bxf1 Rxf1 h5 Ne4 O-O d5 | c6a5 -803 Na5 h5 Bxf1 Rxf1 g5 Ne4 | b7b5 -735 b5 Bxc4 bxc4 h5 Nd8 d5
b5 | b7b5 | r3k2r/p1pqp1bp/2n2pp1/1p6/2bP3P/P1N1BN2/1P3PP1/3RKB1R w Kkq - 0 14 | -725 | 6.5 | good 91 c4f1 | f1c4 -725 Bxc4 bxc4 h5 g5 d5 Nd8 | h4h5 -732 h5 Bxf1 Kxf1 Nd8 hxg6 hxg6 | d4d5 -798 d5 Bxf1 dxc6 Qxd1+ Kxd1 Bxg2
Bxc4 | f1c4 | r3k2r/p1pqp1bp/2n2pp1/1p6/2BP3P/P1N1BN2/1P3PP1/3RK2R b Kkq - 0 14 | -739 | 6.2 | best 99 f1c4 | b5c4 -739 bxc4 h5 g5 h6 Bf8 d5 | a8b8 -321 Rb8 Bxb5 Rxb5 Nxb5 Na5 Nc3 | a7a6 -251 a6 Ba2 Na5 O-O Nc4 Ne4
bxc4 | b5c4 | r3k2r/p1pqp1bp/2n2pp1/8/2pP3P/P1N1BN2/1P3PP1/3RK2R w Kkq - 0 15 | -720 | 6.6 | best 98 b5c4 | d4d5 -720 d5 Nd8 h5 g5 h6 Bf8 | h4h5 -745 h5 gxh5 Rxh5 Nd8 Ne4 Kf8 | c3e4 -788 Ne4 Qg4 Nc5 Na5
h5 | h4h5 | r3k2r/p1pqp1bp/2n2pp1/7P/2pP4/P1N1BN2/1P3PP1/3RK2R b Kkq - 0 15 | -745 | 6.0 | excellent 98 d4d5 | c6a5 -745 Na5 hxg6 hxg6 Rxh8+ Bxh8 d5 | c6d8 -711 Nd8 hxg6 hxg6 Ke2 Kf8 Rxh8+ | g6g5 -689 g5 h6 Bf8 Ne4 Rg8 Nc5
Nd8 | c6d8 | r2nk2r/p1pqp1bp/5pp1/7P/2pP4/P1N1BN2/1P3PP1/3RK2R w Kkq - 1 16 | -693 | 7.2 | excellent 95 c6a5 | h5g6 -693 hxg6 hxg6 Rxh8+ Bxh8 Ne5 fxe5 | c3e4 -732 Ne4 g5 h6 Bf8 Ne5 fxe5 | h5h6 -739 h6 Bf8 Ne4 g5 Ne5 Qc8
Ne5 | f3e5 | r2nk2r/p1pqp1bp/5pp1/4N2P/2pP4/P1N1B3/1P3PP1/3RK2R b Kkq - 2 16 | -789 | 5.2 | good 91 h5g6 | f6e5 -789 fxe5 h6 Bf8 dxe5 Qc8 Rh4 | d7e6 -751 Qe6 Nb5 Qb6 hxg6 fxe5 Rxh7 | d7c8 -728 Qc8 Nxc4 g5 h6 Bf8 b4
Qc8 | d7c8 | r1qnk2r/p1p1p1bp/5pp1/4N2P/2pP4/P1N1B3/1P3PP1/3RK2R w Kkq - 3 17 | -665 | 8.0 | good 88 f6e5 | h5h6 -665 h6 Bxh6 Bxh6 fxe5 Ne4 Qb7 | h5g6 -694 hxg6 fxe5 Rxh7 Rxh7 gxh7 Bh8 | e5c4 -735 Nxc4 gxh5 d5 h6 Rxh5 Kf8
d5 | d4d5 | r1qnk2r/p1p1p1bp/5pp1/3PN2P/2p5/P1N1B3/1P3PP1/3RK2R b Kkq - 0 17 | -783 | 5.3 | good 89 h5h6 | f6e5 -783 fxe5 hxg6 h5 Rh4 Nb7 Nb5 | d8f7 -715 Nf7 Nxc4 gxh5 Rxh5 Nd6 Rd4 | g6h5 -711 gxh5 Nxc4 Nb7 Rh4 f5
fxe5 | f6e5 | r1qnk2r/p1p1p1bp/6p1/3Pp2P/2p5/P1N1B3/1P3PP1/3RK2R w Kkq - 0 18 | -753 | 5.9 | best 97 f6e5 | h5g6 -753 hxg6 hxg6 Rxh8+ Bxh8 Ne4 c6 | c3e4 -814 Ne4 gxh5 Rxh5 h6 Ng3 O-O | g2g4 -837 g4 g5 h6 Bf6 Ne4 Rg8
Bh6 | e3h6 | r1qnk2r/p1p1p1bp/6pB/3Pp2P/2p5/P1N5/1P3PP1/3RK2R b Kkq - 1 18 | -923 | 3.2 | good 89 h5g6 | g7h6 -923 Bxh6 hxg6 hxg6 Kf1 Qb7 Ne4 | g7f6 -843 Bf6 hxg6 hxg6 Ne4 Qg4 Nxf6+ | c8g4 -767 Qg4 Bxg7 Qxg2 Rf1 Rg8 Nb5
Bxh6 | g7h6 | r1qnk2r/p1p1p2p/6pb/3Pp2P/2p5/P1N5/1P3PP1/3RK2R w Kkq - 0 19 | -991 | 2.5 | best 100 g7h6 | h5g6 -991 hxg6 hxg6 Ra1 g5 Rxh6 Rxh6 | f2f4 -1036 f4 gxh5 Rxh5 Qg4 Rxh6 Qxg2 | h1h3 -1067 Rh3 g5 Ne4 Rb8 Rf3 g4
hxg6 | h5g6 | r1qnk2r/p1p1p2p/6Pb/3Pp3/2p5/P1N5/1P3PP1/3RK2R b Kkq - 0 19 | -988 | 2.6 | best 100 h5g6 | h7g6 -988 hxg6 a4 Nf7 g3 Kd8 Rh4 | h6f8 -886 Bf8 Rxh7 Rg8 Ne4 Rxg6 f3 | h6g7 -874 Bg7 Rxh7 O-O d6 Qf5 f3
Nb7 | d8b7 | r1q1k2r/pnp1p2p/6Pb/3Pp3/2p5/P1N5/1P3PP1/3RK2R w Kkq - 1 20 | -715 | 6.7 | inaccuracy 83 h7g6 | h1h6 -715 Rxh6 Kd7 Rxh7 Rg8 Rh1 Qe8 | d5d6 -839 d6 cxd6 Rxh6 Kd7 Rxh7 Rxh7 | g2g4 -885 g4 Bg7 Ne4 h6 Rc1 Qd8
Ne4 | c3e4 | r1q1k2r/pnp1p2p/6Pb/3Pp3/2p1N3/P7/1P3PP1/3RK2R b Kkq - 2 20 | -965 | 2.8 | good 84 h1h6 | h7g6 -965 hxg6 f3 Kf7 Rh3 Qf8 Rg3 | c8g4 -889 Qg4 Rxh6 Qxe4+ Kf1 Qf4 Rxh7 | h6g7 -870 Bg7 gxh7 Qg4 f3 Qf4 Nf2
hxg6 | h7g6 | r1q1k2r/pnp1p3/6pb/3Pp3/2p1N3/P7/1P3PP1/3RK2R w Kkq - 0 21 | -906 | 3.4 | best 97 h7g6 | f2f3 -906 f3 c6 d6 exd6 Rxd6 Bd2+ | e1f1 -968 Kf1 Qg4 Re1 a6 Rh3 Qf4 | e4c3 -983 Nc3 Qg4 Kf1 Qf4 Re1 a6
Rxh6 | h1h6 | r1q1k2r/pnp1p3/6pR/3Pp3/2p1N3/P7/1P3PP1/3RK3 b kq - 0 21 | -1059 | 2.5 | excellent 96 f2f3 | h8h6 -1059 Rxh6 f3 Qf5 Kd2 Qf4+ Kc2 | e8f7 -825 Kf7 Ng5+ Kf6 Rxh8 Qxh8 Nh3 | h8f8 -707 Rf8 f3 c3 Rh4 Qf5 bxc3
Rxh6 | h8h6 | r1q1k3/pnp1p3/6pr/3Pp3/2p1N3/P7/1P3PP1/3RK3 w q - 0 22 | -978 | 2.7 | best 99 h8h6 | f2f3 -978 f3 Nd6 Nc3 g5 Kf2 e4 | e4g3 -1053 Ng3 Qg4 Rc1 g5 Rc3 Qf4 | e1d2 -1159 Kd2 Qg4 Ng3 c3+ bxc3 Rh2
Kd2 | e1d2 | r1q1k3/pnp1p3/6pr/3Pp3/2p1N3/P7/1P1K1PP1/3R4 b q - 1 22 | -1044 | 2.5 | excellent 99 f2f3 | h6h2 -1044 Rh2 Re1 Nd6 Nxd6+ exd6 Kc1 | c7c6 -1035 c6 d6 exd6 Kc1 Ke7 f3 | h6h4 -1031 Rh4 Ke3 c6 Ng3 cxd5 Rxd5
c6 | c7c6 | r1q1k3/pn2p3/2p3pr/3Pp3/2p1N3/P7/1P1K1PP1/3R4 w q - 0 23 | -1108 | 2.5 | best 100 h6h2 | d5d6 -1108 d6 Nxd6 Nxd6+ exd6 g3 d5 | e4c3 -1127 Nc3 Nd6 Kc1 cxd5 Rxd5 Rh1+ | d5c6 -1149 dxc6 Qxc6 Re1 Nd6 Nc3 Qxg2
d6 | d5d6 | r1q1k3/pn2p3/2pP2pr/4p3/2p1N3/P7/1P1K1PP1/3R4 b q - 0 23 | -1177 | 2.5 | best 100 d5d6 | e7d6 -1177 exd6 Re1 Qd8 g4 Qa5+ Ke2 | b7d6 -1162 Nxd6 Ng3 c3+ Kxc3 Nb5+ Kd3 | h6h4 -1095 Rh4 Re1 Qd8 d7+ Qxd7+ Kc1
c3+ | c4c3 | r1q1k3/pn2p3/2pP2pr/4p3/4N3/P1p5/1P1K1PP1/3R4 w q - 0 24 | -996 | 2.5 | excellent 100 e7d6 | d2c3 -996 Kxc3 exd6 Nxd6+ Nxd6 Rxd6 Ke7 | b2c3 -1075 bxc3 exd6 Rb1 Kf8 Ng3 Ke7 | e4c3 -1116 Nxc3 exd6 Kc1 Qd8 Kb1 d5
Nxc3 | e4c3 | r1q1k3/pn2p3/2pP2pr/4p3/8/P1N5/1P1K1PP1/3R4 b q - 0 24 | -1106 | 2.5 | excellent 100 d2c3 | e7d6 -1106 exd6 f4 Rh2 Kc1 Qd8 Kb1 | c8f5 -1077 Qf5 d7+ Qxd7+ Kc2 Qf5+ Kc1 | c8g4 -1067 Qg4 d7+ Qxd7+ Ke3
g5 | g6g5 | r1q1k3/pn2p3/2pP3r/4p1p1/8/P1N5/1P1K1PP1/3R4 w q - 0 25 | -1022 | 2.5 | excellent 100 e7d6 | d6d7 -1022 d7+ Qxd7+ Kc1 | d6e7 -1085 dxe7 Qe6 Kc1 Qxe7 Kd2 g4 | a3a4 -1101 a4 Nxd6 Ke1 Rh1+ Kd2
Kc2 | d2c2 | r1q1k3/pn2p3/2pP3r/4p1p1/8/P1N5/1PK2PP1/3R4 b q - 1 25 | -1134 | 2.5 | excellent 100 d6d7 | c8f5 -1134 Qf5+ Kc1 Qf4+ Kb1 exd6 f3 | e7d6 -1129 exd6 f3 Qe6 Kc1 Rh4 g3 | b7d6 -1114 Nxd6 Kb1 Qf5+ Ka1 Qf8 Re1
Qf5+ | c8f5 | r3k3/pn2p3/2pP3r/4pqp1/8/P1N5/1PK2PP1/3R4 w q - 2 26 | -1154 | 2.5 | best 100 c8f5 | c2c1 -1154 Kc1 Qf4+ Kb1 Nxd6 g3 Qxf2 | c2b3 -1214 Kb3 Nc5+ Ka2 Qf7+ Kb1 Rxd6 | c2d2 -1297 Kd2 Qxf2+ Kc1 Nxd6 Rd2 Qf1+
Kc1 | c2c1 | r3k3/pn2p3/2pP3r/4pqp1/8/P1N5/1P3PP1/2KR4 b q - 3 26 | -1177 | 2.5 | best 100 c2c1 | e7d6 -1177 exd6 a4 Qf4+ Kb1 Rh4 | b7d6 -1161 Nxd6 Rxd6 Qf4+ Kb1 Rh1+ Rd1 | f5f4 -1099 Qf4+ Kb1 Nxd6 Rf1 g4 Ka1
Nxd6 | b7d6 | r3k3/p3p3/2pn3r/4pqp1/8/P1N5/1P3PP1/2KR4 w q - 0 27 | -1157 | 2.5 | excellent 100 e7d6 | f2f3 -1157 f3 Qf6 Re1 Rh4 Kb1 a6 | d1f1 -1168 Rf1 Qf4+ Kb1 Rh2 a4 Rd8 | d1d2 -1229 Rd2 Rh2 f3 Qf4 Ne2 Rh1+
Re1 | d1e1 | r3k3/p3p3/2pn3r/4pqp1/8/P1N5/1P3PP1/2K1R3 b q - 1 27 | -1325 | 2.5 | excellent 100 f2f3 | f5f2 -1325 Qxf2 Rd1 Rh2 Rd2 Qf1+ Nd1 | f5f4 -1263 Qf4+ Kb1 Qxf2 Rd1 Qxg2 Ka2 | h6h2 -1194 Rh2 Nd1 Qf4+ Kb1 Qd2 Rg1
Qxf2 | f5f2 | r3k3/p3p3/2pn3r/4p1p1/8/P1N5/1P3qP1/2K1R3 w q - 0 28 | -1282 | 2.5 | best 100 f5f2 | e1d1 -1282 Rd1 Qxg2 Kb1 Qf2 Ka1 Rh4 | e1e2 -1579 Re2 Rh1+ Kc2 Qf5+ Kb3 Qf4 | b2b4 -1664 b4 Qxe1+ Kc2 Qf2+ Kb3 Qxg2
Re2 | e1e2 | r3k3/p3p3/2pn3r/4p1p1/8/P1N5/1P2RqP1/2K5 b q - 1 28 | -1386 | 2.5 | excellent 100 e1d1 | f2f1 -1386 Qf1+ Kc2 Rh1 Rxe5 Qc1+ Kd3 | h6h1 -1376 Rh1+ Kc2 Qf5+ Kb3 Qf7+ Kc2 | f2f4 -1359 Qf4+ Kc2 Qf5+ Kb3 Qf7+ Kc2
Qf4+ | f2f4 | r3k3/p3p3/2pn3r/4p1p1/5q2/P1N5/1P2R1P1/2K5 w q - 2 29 | -1374 | 2.5 | excellent 100 f2f1 | c1c2 -1374 Kc2 Qf5+ Kb3 Qf7+ Kc2 Qh7+ | e2d2 -1504 Rd2 Rh1+ Kc2 Nc4 Nb1 Qe4+ | e2e3 -1742 Re3 Qxe3+ Kc2 Qf2+ Kd3 Qg3+
Kd1 | c1d1 | r3k3/p3p3/2pn3r/4p1p1/5q2/P1N5/1P2R1P1/3K4 b q - 3 29 | -1785 | 2.5 | excellent 100 c1c2 | h6h1 -1785 Rh1+ Re1 Qd4+ Ke2 Qg4+ Kd2 | d6b5 -1416 Nb5 Kc2 Nd4+ Kd1 Rh1+ Re1 | a8d8 -1407 Rd8 Rd2 Rh1+ Kc2 Qf1 Rd1
Rh4 | h6h4 | r3k3/p3p3/2pn4/4p1p1/5q1r/P1N5/1P2R1P1/3K4 w q - 4 30 | -1425 | 2.5 | excellent 100 h6h1 | d1c2 -1425 Kc2 Rh1 Rd2 Ne4 Nb1 Nxd2 | e2e1 -1520 Re1 Nc4 Ne4 Ne3+ Kc1 Nxg2+ | e2d2 -1613 Rd2 Rh1+ Kc2 Ne4 Nb1 Nxd2
Kc2 | d1c2 | r3k3/p3p3/2pn4/4p1p1/5q1r/P1N5/1PK1R1P1/8 b q - 5 30 | -1654 | 2.5 | best 100 d1c2 | d6f5 -1654 Nf5 g3 Nd4+ Kd3 Qxg3+ Re3 | f4f5 -1610 Qf5+ Kb3 Rb8+ Ka2 Qf7+ Kb1 | d6b5 -1534 Nb5 g3 Nd4+ Kd3 Qxg3+ Re3
Rh1 | h4h1 | r3k3/p3p3/2pn4/4p1p1/5q2/P1N5/1PK1R1P1/7r w q - 6 31 | -1413 | 2.5 | excellent 100 d6f5 | b2b4 -1413 b4 Rc1+ Kb2 Rxc3 Kxc3 Qc1+ | c2d3 -1564 Kd3 e4+ Kd4 Rc1 a4 e3+ | c3d1 -1705 Nd1 Qa4+ b3 Qxa3 Nc3 Rc1+
Rd2 | e2d2 | r3k3/p3p3/2pn4/4p1p1/5q2/P1N5/1PKR2P1/7r b q - 7 31 | -1500 | 2.5 | excellent 100 b2b4 | f4f5 -1500 Qf5+ Rd3 Rh2 Nb1 Rxg2+ Nd2 | d6e4 -1455 Ne4 Nb1 Rxb1 Kxb1 Nxd2+ Kc2 | a8b8 -1353 Rb8 b4 Ne4 Nxe4 Qxe4+ Kb3
Qf1 | f4f1 | r3k3/p3p3/2pn4/4p1p1/8/P1N5/1PKR2P1/5q1r w q - 8 32 | -1323 | 2.5 | excellent 100 f4f5 | d2d1 -1323 Rd1 Qxg2+ Kc1 Qf3 Rxh1 Qxh1+ | c3d1 -1407 Nd1 e4 a4 e3 Nxe3 Qb1+ | d2d6 -1568 Rxd6 exd6 b4 Qxg2+ Kb3 Rb8
Ne4 | c3e4 | r3k3/p3p3/2pn4/4p1p1/4N3/P7/1PKR2P1/5q1r b q - 9 32 | #-4 | 2.5 | excellent 100 d2d1 | d6e4 #-4 Nxe4 Rd3 Rb8 Rd8+ Kxd8 b3 | f1c1 #-6 Qc1+ Kd3 Qc4+ Ke3 Qxe4+ Kf2 | f1b1 #-6 Qb1+ Kb3 Nxe4 Rd5 Rb8+ Ka4
Qb1+ | f1b1 | r3k3/p3p3/2pn4/4p1p1/4N3/P7/1PKR2P1/1q5r w q - 10 33 | #-5 | 2.5 | excellent 100 d6e4 | c2b3 #-5 Kb3 Nxe4 Rd5 Rb8+ Ka4 Qxb2 | c2c3 #-5 Kc3 Nxe4+ Kb4 a5+ Kb3 Rb8+
Kb3 | c2b3 | r3k3/p3p3/2pn4/4p1p1/4N3/PK6/1P1R2P1/1q5r b q - 11 33 | #-5 | 2.5 | best 100 c2b3 | b1e4 #-5 Qxe4 Rd4 Qxd4 Kc2 Ne4 Kb3 | a8b8 #-5 Rb8+ Ka4 Nxe4 Ka5 Nxd2 b4 | d6e4 #-5 Nxe4 Rd8+ Rxd8 g3 Rb8+ Ka4
Nxe4 | d6e4 | r3k3/p3p3/2p5/4p1p1/4n3/PK6/1P1R2P1/1q5r w q - 0 34 | #-4 | 2.5 | best 100 b1e4 | d2d5 #-4 Rd5 Rb8+ Ka4 Qxb2 Rd8+ Rxd8 | d2d8 #-4 Rd8+ Rxd8 g3 Rb8+ Ka4 Qxb2 | d2c2 #-4 Rc2 Rb8+ Ka4 Qxc2+ Ka5 Qxb2
g3 | g2g3 | r3k3/p3p3/2p5/4p1p1/4n3/PK4P1/1P1R4/1q5r b q - 0 34 | #-3 | 2.5 | excellent 100 d2d5 | a8b8 #-3 Rb8+ Ka4 Nc5+ Ka5 Rb5# | e4c5 #-4 Nc5+ Kc3 Rc1+ Rc2 Qxc2+ Kb4 | a7a5 #-4 a5 Rc2 a4+ Kb4 Qxc2 g4
g4 | g5g4 | r3k3/p3p3/2p5/4p3/4n1p1/PK4P1/1P1R4/1q5r w q - 0 35 | #-4 | 2.5 | excellent 100 a8b8 | d2d5 #-4 Rd5 cxd5 Ka4 Qxb2 Ka5 Qb6+ | d2c2 #-4 Rc2 Rb8+ Ka4 Qxc2+ Ka5 Qxb2 | b3b4 #-4 Kb4 Nxd2 Kc3 Rc1+ Kxd2 Qc2+
Rf2 | d2f2 | r3k3/p3p3/2p5/4p3/4n1p1/PK4P1/1P3R2/1q5r b q - 1 35 | #-3 | 2.5 | excellent 100 d2d5 | a8b8 #-3 Rb8+ Ka4 Nc5+ Ka5 Rb5# | b1d3 #-3 Qd3+ Ka2 Nc3+ bxc3 Qb1# | e4c5 #-4 Nc5+ Kc3 Rc1+ Rc2 Rxc2+ Kb4
Nc5+ | e4c5 | r3k3/p3p3/2p5/2n1p3/6p1/PK4P1/1P3R2/1q5r w q - 2 36 | #-3 | 2.5 | excellent 100 a8b8 | b3c3 #-3 Kc3 Qd3+ Kb4 Qd4+ Ka5 Qa4# | b3b4 #-3 Kb4 Qe4+ Kc3 Qd4+ Kc2 Qd3# | b3c4 #-3 Kc4 Rc1+ Rc2 Rxc2+ Kb4 a5#
Kb4 | b3b4 | r3k3/p3p3/2p5/2n1p3/1K4p1/P5P1/1P3R2/1q5r b q - 3 36 | #-3 | 2.5 | best 100 b3c3 | a8b8 #-3 Rb8+ Kxc5 Qc1+ Rc2 Qxc2# | b1e4 #-3 Qe4+ Kc3 Rc1+ Kd2 Qe1# | b1e1 #-4 Qe1+ Kxc5 Qe4 Rf8+ Kxf8 a4
Rb8+ | a8b8 | 1r2k3/p3p3/2p5/2n1p3/1K4p1/P5P1/1P3R2/1q5r w - - 4 37 | #-2 | 2.5 | best 100 a8b8 | b4c5 #-2 Kxc5 Rc1+ Rc2 Rxc2# | b4c4 #-2 Kc4 Rc1+ Rc2 Rxc2# | b4c3 #-1 Kc3 Qd3#
Kc4 | b4c4 | 1r2k3/p3p3/2p5/2n1p3/2K3p1/P5P1/1P3R2/1q5r b - - 5 37 | #-2 | 2.5 | best 100 b4c5 | h1c1 #-2 Rc1+ Rc2 Rxc2# | b1c1 #-2 Qc1+ Rc2 Qxc2# | b1d3 #-2 Qd3+ Kxc5 Qb5#
Qd3+ | b1d3 | 1r2k3/p3p3/2p5/2n1p3/2K3p1/P2q2P1/1P3R2/7r w - - 6 38 | #-1 | 2.5 | best 100 h1c1 | c4c5 #-1 Kxc5 Qb5#
Kxc5 | c4c5 | 1r2k3/p3p3/2p5/2K1p3/6p1/P2q2P1/1P3R2/7r b - - 0 38 | #-1 | 2.5 | best 100 c4c5 | d3b5 #-1 Qb5# | d3d5 #-1 Qd5# | h1c1 #-2 Rc1+ Rc2 Rxc2#
Qd4+ | d3d4 | 1r2k3/p3p3/2p5/2K1p3/3q2p1/P5P1/1P3R2/7r w - - 1 39 | #-1 | 2.5 | excellent 100 d3b5 | c5c6 #-1 Kxc6 Qc4#
Kxc6 | c5c6 | 1r2k3/p3p3/2K5/4p3/3q2p1/P5P1/1P3R2/7r b - - 0 39 | #-1 | 2.5 | best 100 c5c6 | d4c4 #-1 Qc4# | d4d6 #-1 Qd6# | h1c1 #-2 Rc1+ Rc2 Rxc2#
Qe4+ | d4e4 | 1r2k3/p3p3/2K5/4p3/4q1p1/P5P1/1P3R2/7r w - - 1 40 | #-2 | 2.5 | excellent 100 d4c4 | c6c5 #-2 Kc5 Rc1+ Rc2 Rxc2# | c6c7 #-1 Kc7 Qb7#
Kc7 | c6c7 | 1r2k3/p1K1p3/8/4p3/4q1p1/P5P1/1P3R2/7r b - - 2 40 | #-1 | 2.5 | excellent 100 c6c5 | e4b7 #-1 Qb7# | b8b7 #-2 Rb7+ Kc8 Qc6# | b8a8 #-4 Ra8 Rf8+ Kxf8 b4 Rc1+ Kd7
Qb7# | e4b7 | 1r2k3/pqK1p3/8/4p3/6p1/P5P1/1P3R2/7r w - - 3 41 | #0 | 2.5 | best 100 e4b7
`;

/** What Rust says was wrong with these half-moves (`crates/analysis/src/explain.rs`). */
const EXPLANATIONS: Readonly<Record<number, Explanation>> = {
	15: { kind: 'misses', tactic: null, gain: { kind: 'back' } },
	16: { kind: 'weakens', was: 'better', is: 'equal' },
	17: { kind: 'weakens', was: 'equal', is: 'worse' },
	18: { kind: 'misses', tactic: null, gain: { kind: 'back' } },
	21: {
		kind: 'allows',
		tactic: {
			motif: 'discoveredAttack',
			by: { role: 'b', square: 'e6' },
			targets: [{ role: 'q', square: 'c4' }],
			isNew: true
		},
		gain: { kind: 'material' }
	},
	25: { kind: 'misses', tactic: null, gain: { kind: 'back' } },
	38: {
		kind: 'allows',
		tactic: {
			motif: 'hangingPiece',
			by: { role: 'r', square: 'h6' },
			targets: [{ role: 'b', square: 'h6' }],
			isNew: true
		},
		gain: { kind: 'piece', role: 'b', square: null }
	}
};

/** The kinds of moves in the order in which Rust counts them. */
const KINDS: readonly Label[] = [
	'brilliant',
	'great',
	'best',
	'excellent',
	'good',
	'book',
	'inaccuracy',
	'mistake',
	'miss',
	'blunder'
];

const LEAVES_THEORY_AT = 10;
/** In known theory a Best, Excellent or Good move is shown as Book. */
const kindOf = (label: Label, ply: number): Label =>
	ply < LEAVES_THEORY_AT && ['best', 'excellent', 'good'].includes(label) ? 'book' : label;

const scoreOf = (text: string): Score =>
	text.startsWith('#') ? { kind: 'mate', value: Number(text.slice(1)) } : { kind: 'cp', value: Number(text) };

const rows = POSITIONS.trim()
	.split('\n')
	.map((row, ply) => {
		const [san, uci, fen, score, percent, played, ...lines] = row.split(' | ');
		const [label, accuracy, best] = played!.split(' ') as [Label, string, string];
		return {
			san: san!,
			uci: uci!,
			fen: fen!,
			position: {
				score: scoreOf(score!),
				whitePercent: Number(percent),
				played: best
					? {
							label: kindOf(label, ply),
							accuracy: Number(accuracy),
							best,
							explanation: EXPLANATIONS[ply] ?? null
						}
					: null,
				lines: lines.map((line) => {
					const [first, score, ...sans] = line.split(' ');
					return { first: first!, score: scoreOf(score!), sans };
				})
			}
		};
	});

/** The game's moves, as they are on the board when it is opened. */
export const GAME_STUDY: Study = study(
	rows[0]!.fen,
	rows
		.slice(1)
		.map(({ san, uci, fen }, i) => [
			san,
			i,
			fen,
			{ uci, isCheck: /[+#]$/.test(san), status: san.endsWith('#') ? 'checkmate' : 'ongoing' }
		]),
	{ white: 'Ann Marlowe', black: 'Ben Okafor', result: '0-1', canUndo: false }
);

export const GAME: Game = {
	id: 7,
	source: 'pgn',
	white: 'Ann Marlowe',
	black: 'Ben Okafor',
	whiteElo: 1540,
	blackElo: 1585,
	result: '0-1',
	timeControl: '900+10',
	speed: 'rapid',
	eco: 'D90',
	opening: 'Grünfeld Defense: Flohr Variation',
	whiteAccuracy: 80.3,
	blackAccuracy: 91.9,
	playedOn: '2026-12-18',
	moves: 40,
	mySide: 'white',
	outcome: 'lost',
	excluded: false
};

const positions = rows.map(({ position }) => position);

const countsOf = (positions: Report['positions'], isWhite: boolean) =>
	KINDS.map((label) => ({
		label,
		moves: positions.filter(({ played }, ply) => played?.label === label && (ply % 2 === 1) === isWhite)
			.length
	}));

export const REVIEW: Report = {
	game: GAME.id,
	pass: 'quick',
	deep: null,
	queuedDeep: null,
	status: { kind: 'done' },
	done: positions.length,
	of: positions.length,
	leavesTheoryAt: LEAVES_THEORY_AT,
	white: { accuracy: 80.3, rating: 1650, counts: countsOf(positions, true) },
	black: { accuracy: 91.9, rating: 2800, counts: countsOf(positions, false) },
	middlegame: 20,
	endgame: 42,
	moments: [
		{ ply: 21, loss: 31.7, isMissedWin: false },
		{ ply: 25, loss: 16.1, isMissedWin: false },
		{ ply: 18, loss: 13.3, isMissedWin: false }
	],
	positions
};

/** The same game while the engine is at its `done`th position, or where it stopped. */
export const reviewedTo = (done: number, status: Report['status'] = { kind: 'reviewing' }): Report => {
	const known = positions.slice(0, done);
	return {
		...REVIEW,
		status,
		done,
		positions: known,
		white: { ...REVIEW.white, counts: countsOf(known, true) },
		black: { ...REVIEW.black, counts: countsOf(known, false) },
		moments: REVIEW.moments.filter(({ ply }) => ply < done),
		middlegame: done > 20 ? 20 : null,
		endgame: done > 42 ? 42 : null
	};
};

/** The same review with other kinds for some half-moves, because this game has no Brilliant and no Great move. */
export function reviewedWith(kinds: Readonly<Record<number, Label>>): Report {
	const changed = positions.map((position, ply) => ({
		...position,
		played: position.played && { ...position.played, label: kinds[ply] ?? position.played.label }
	}));
	return {
		...REVIEW,
		positions: changed,
		white: { ...REVIEW.white, counts: countsOf(changed, true) },
		black: { ...REVIEW.black, counts: countsOf(changed, false) }
	};
}
