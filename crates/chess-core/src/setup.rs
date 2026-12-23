//! Setting up a position by hand (FR-ANA-02).

use shakmaty::{
    Bitboard, Board, CastlingMode, CastlingSide, Chess, Color, Position, PositionError,
    PositionErrorKinds, Role, Setup, Square, fen::Fen,
};

use crate::{CoreError, position::to_fen};

/// A rule that a position breaks, so that no game can reach it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PositionProblem {
    /// There is no piece on the board.
    EmptyBoard,
    /// White has no king.
    NoWhiteKing,
    /// Black has no king.
    NoBlackKing,
    /// White has more than one king.
    TooManyWhiteKings,
    /// Black has more than one king.
    TooManyBlackKings,
    /// A pawn is on the first or the last rank.
    PawnOnLastRank,
    /// The side that just moved is in check.
    WrongSideInCheck,
    /// No last move can have given this check, for example by three pieces at once.
    ImpossibleCheck,
    /// A side has more pieces than it can get, counting promoted pawns.
    TooManyPieces,
    /// A side may castle, but its king or rook is not at home.
    Castling,
    /// No pawn can have just moved past the en passant square.
    EnPassant,
}

/// The four ways to castle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "four rights that are independent of each other"
)]
pub struct Castling {
    /// White, on the king's side.
    pub white_short: bool,
    /// White, on the queen's side.
    pub white_long: bool,
    /// Black, on the king's side.
    pub black_short: bool,
    /// Black, on the queen's side.
    pub black_long: bool,
}

/// A position as the player puts it together. It doesn't have to be a legal one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    /// The pieces, as in the first field of a FEN.
    pub board: String,
    /// Whether White is to move.
    pub is_white_to_move: bool,
    /// Who may still castle. What the pieces don't allow is left out.
    pub castling: Castling,
    /// The square that a pawn has just moved past, if it can be taken there. Left out if it can't.
    pub en_passant: Option<String>,
}

impl Draft {
    /// The draft of a position given as FEN, legal or not.
    ///
    /// # Errors
    /// Fails if the text is not a FEN.
    pub fn from_fen(fen: &str) -> Result<Self, CoreError> {
        let setup = read_setup(fen)?;
        let may = |rook: Square| setup.castling_rights.contains(rook);
        Ok(Self {
            board: setup.board.board_fen().to_string(),
            is_white_to_move: setup.turn.is_white(),
            castling: Castling {
                white_short: may(Square::H1),
                white_long: may(Square::A1),
                black_short: may(Square::H8),
                black_long: may(Square::A8),
            },
            en_passant: setup.ep_square.map(|square| square.to_string()),
        })
    }
}

fn read_setup(fen: &str) -> Result<Setup, CoreError> {
    let fen: Fen = fen
        .trim()
        .parse()
        .map_err(|e: shakmaty::fen::ParseFenError| CoreError::InvalidFen(e.to_string()))?;
    Ok(fen.into_setup())
}

/// What can be made of a [`Draft`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DraftCheck {
    /// The position as FEN, if it breaks no rule.
    pub fen: Option<String>,
    /// The rules it breaks.
    pub problems: Vec<PositionProblem>,
    /// Who could still castle with these pieces.
    pub castling: Castling,
    /// The squares on which a pawn could be taken en passant.
    pub en_passant: Vec<String>,
}

/// Checks a position that the player puts together, and says what else can be chosen for it.
///
/// # Errors
/// Fails if the board can't be read as the first field of a FEN.
pub fn check_draft(draft: &Draft) -> Result<DraftCheck, CoreError> {
    let board = Board::from_ascii_board_fen(draft.board.as_bytes())
        .map_err(|e| CoreError::InvalidFen(e.to_string()))?;
    let turn = Color::from_white(draft.is_white_to_move);
    let is_home = |color: Color, side: CastlingSide| {
        let king = color.fold_wb(Square::E1, Square::E8);
        let rook = home_of_rook(color, side);
        board.piece_at(king) == Some(Role::King.of(color))
            && board.piece_at(rook) == Some(Role::Rook.of(color))
    };
    let castling = Castling {
        white_short: is_home(Color::White, CastlingSide::KingSide),
        white_long: is_home(Color::White, CastlingSide::QueenSide),
        black_short: is_home(Color::Black, CastlingSide::KingSide),
        black_long: is_home(Color::Black, CastlingSide::QueenSide),
    };
    let wanted = &draft.castling;
    let rights: Bitboard = [
        (wanted.white_short && castling.white_short, Square::H1),
        (wanted.white_long && castling.white_long, Square::A1),
        (wanted.black_short && castling.black_short, Square::H8),
        (wanted.black_long && castling.black_long, Square::A8),
    ]
    .into_iter()
    .filter_map(|(has_right, rook)| has_right.then_some(rook))
    .collect();
    let mut setup = Setup {
        board,
        turn,
        castling_rights: rights,
        ..Setup::empty()
    };

    let en_passant: Vec<Square> = Bitboard::from(turn.relative_rank(shakmaty::Rank::Sixth))
        .into_iter()
        .filter(|&square| {
            let mut setup = setup.clone();
            setup.ep_square = Some(square);
            setup
                .position::<Chess>(CastlingMode::Standard)
                .is_ok_and(|pos| pos.legal_ep_square() == Some(square))
        })
        .collect();
    setup.ep_square = draft
        .en_passant
        .as_ref()
        .and_then(|square| square.parse().ok())
        .filter(|square| en_passant.contains(square));

    let (fen, problems) = match setup.clone().position::<Chess>(CastlingMode::Standard) {
        Ok(pos) => (Some(to_fen(&pos)), Vec::new()),
        Err(error) => (None, problems_of(&setup, &error)),
    };
    Ok(DraftCheck {
        fen,
        problems,
        castling,
        en_passant: en_passant.iter().map(ToString::to_string).collect(),
    })
}

/// The rules that a position given as FEN breaks. Empty for a legal one.
///
/// # Errors
/// Fails if the text is not a FEN.
pub fn position_problems(fen: &str) -> Result<Vec<PositionProblem>, CoreError> {
    let setup = read_setup(fen)?;
    Ok(
        match setup.clone().position::<Chess>(CastlingMode::Standard) {
            Ok(_) => Vec::new(),
            Err(error) => problems_of(&setup, &error),
        },
    )
}

fn home_of_rook(color: Color, side: CastlingSide) -> Square {
    match side {
        CastlingSide::KingSide => color.fold_wb(Square::H1, Square::H8),
        CastlingSide::QueenSide => color.fold_wb(Square::A1, Square::A8),
    }
}

fn problems_of(setup: &Setup, error: &PositionError<Chess>) -> Vec<PositionProblem> {
    let kinds = error.kinds();
    if kinds.contains(PositionErrorKinds::EMPTY_BOARD) {
        return vec![PositionProblem::EmptyBoard];
    }
    let king_count = |color| (setup.board.kings() & setup.board.by_color(color)).count();
    let (white, black) = (king_count(Color::White), king_count(Color::Black));
    let has = |kind| kinds.contains(kind);
    let is_kings_fault = white != 1 || black != 1;
    [
        (white == 0, PositionProblem::NoWhiteKing),
        (black == 0, PositionProblem::NoBlackKing),
        (white > 1, PositionProblem::TooManyWhiteKings),
        (black > 1, PositionProblem::TooManyBlackKings),
        (
            has(PositionErrorKinds::PAWNS_ON_BACKRANK),
            PositionProblem::PawnOnLastRank,
        ),
        // Without one king on each side, whatever is said about checks is noise.
        (
            has(PositionErrorKinds::OPPOSITE_CHECK) && !is_kings_fault,
            PositionProblem::WrongSideInCheck,
        ),
        (
            has(PositionErrorKinds::IMPOSSIBLE_CHECK) && !is_kings_fault,
            PositionProblem::ImpossibleCheck,
        ),
        (
            has(PositionErrorKinds::TOO_MUCH_MATERIAL),
            PositionProblem::TooManyPieces,
        ),
        (
            has(PositionErrorKinds::INVALID_CASTLING_RIGHTS),
            PositionProblem::Castling,
        ),
        (
            has(PositionErrorKinds::INVALID_EP_SQUARE),
            PositionProblem::EnPassant,
        ),
    ]
    .into_iter()
    .filter_map(|(is_broken, problem)| is_broken.then_some(problem))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::STARTING_FEN;

    const START_BOARD: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR";

    fn draft(board: &str) -> Draft {
        Draft {
            board: board.to_owned(),
            is_white_to_move: true,
            castling: Castling {
                white_short: true,
                white_long: true,
                black_short: true,
                black_long: true,
            },
            en_passant: None,
        }
    }

    // Verifies: FR-ANA-02
    #[test]
    fn every_broken_rule_is_named() {
        use PositionProblem::*;
        for (fen, problems) in [
            (STARTING_FEN, vec![]),
            ("8/8/8/8/8/8/8/8 w - - 0 1", vec![EmptyBoard]),
            ("4k3/8/8/8/8/8/8/3KK3 w - - 0 1", vec![TooManyWhiteKings]),
            ("8/8/8/8/8/8/8/4K3 w - - 0 1", vec![NoBlackKing]),
            (
                "kk6/8/8/8/8/8/8/P7 w - - 0 1",
                vec![NoWhiteKing, TooManyBlackKings, PawnOnLastRank],
            ),
            ("4k3/8/8/8/8/8/8/4RK2 w - - 0 1", vec![WrongSideInCheck]),
            // What is wrong with the kings comes first.
            ("4k3/8/8/8/8/8/8/2KKR3 w - - 0 1", vec![TooManyWhiteKings]),
            ("4k3/8/5N2/1B6/8/8/8/K3R3 b - - 0 1", vec![ImpossibleCheck]),
            ("4k3/8/8/8/8/8/8/4K3 w K - 0 1", vec![Castling]),
            ("4k3/8/8/8/8/8/8/4K3 w - e6 0 1", vec![EnPassant]),
            (
                "4k3/QQQQQQQ1/QQQ5/8/8/8/8/4K3 b - - 0 1",
                vec![TooManyPieces],
            ),
        ] {
            let mut found = position_problems(fen).unwrap();
            // Three queens around a king break this rule too.
            if fen.contains("QQQQQQQ1") {
                found.retain(|problem| *problem != ImpossibleCheck);
            }
            assert_eq!(found, problems, "{fen}");
        }
        assert!(position_problems("hello").is_err());
    }

    // Verifies: FR-ANA-02
    #[test]
    fn a_draft_offers_what_its_pieces_allow() {
        let start = check_draft(&draft(START_BOARD)).unwrap();
        assert_eq!(start.fen.as_deref(), Some(STARTING_FEN));

        // The rook on h1 is gone, and White's king isn't at home for the other one either.
        let moved = check_draft(&draft("4k2r/8/8/8/8/8/8/R2K4")).unwrap();
        assert_eq!(
            moved.fen.as_deref(),
            Some("4k2r/8/8/8/8/8/8/R2K4 w k - 0 1")
        );
        assert!(moved.castling.black_short && !moved.castling.white_long);

        let mut pawns = draft("4k3/8/8/3pP3/8/8/8/4K3");
        assert_eq!(check_draft(&pawns).unwrap().en_passant, ["d6"]);
        pawns.en_passant = Some("d6".to_owned());
        assert_eq!(
            check_draft(&pawns).unwrap().fen.as_deref(),
            Some("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1")
        );
        pawns.is_white_to_move = false;
        assert_eq!(
            check_draft(&pawns).unwrap().fen.as_deref(),
            Some("4k3/8/8/3pP3/8/8/8/4K3 b - - 0 1")
        );

        let two_kings = check_draft(&draft("4k3/8/8/8/8/8/8/3KK3")).unwrap();
        assert_eq!(two_kings.fen, None);
        assert_eq!(two_kings.problems, [PositionProblem::TooManyWhiteKings]);
        assert!(check_draft(&draft("nonsense")).is_err());
    }

    #[test]
    fn a_draft_comes_from_any_fen() {
        for fen in [
            STARTING_FEN,
            "rnbqkbnr/ppp1pppp/8/8/3pP3/8/PPPP1PPP/RNBQKBNR b Kq e3 0 3",
        ] {
            let draft = Draft::from_fen(fen).unwrap();
            let checked = check_draft(&draft).unwrap().fen.unwrap();
            // The counters start again, because a position that is set up has no past.
            let fields = |fen: &str| fen.split(' ').take(4).collect::<Vec<_>>().join(" ");
            assert_eq!(fields(&checked), fields(fen));
        }
        assert!(Draft::from_fen("4KK2/8/8/8/8/8/8/8 b").is_ok());
        assert!(Draft::from_fen("nothing").is_err());
    }
}
