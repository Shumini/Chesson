//! What was wrong with a move, as the review page gets it. The page makes the sentences (FR-REV-07, NFR-I18N-01), and
//! takes the moves in them from the engine's lines, which it has already.

use chesson_analysis::{Explanation, Gain, Standing};
use chesson_core::{Motif, Placed, Tactic, shakmaty::Role};
use serde::Serialize;
use specta::Type;

/// Why a move was an Inaccuracy, a Mistake or a Blunder.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum ExplanationDto {
    /// The other side mates in so many moves.
    AllowsMate {
        moves: u32,
        /// It threatened to before, and nothing was done about it.
        was_threatened: bool,
    },
    /// The player could have mated in so many moves.
    MissesMate { moves: u32 },
    /// The game is drawn, because the other side has no move.
    Stalemates,
    /// The answer of the other side wins something.
    Allows {
        tactic: Option<TacticDto>,
        gain: GainDto,
    },
    /// The best move would have won something.
    Misses {
        tactic: Option<TacticDto>,
        gain: GainDto,
    },
    /// Nothing is won or lost, but the player stands worse than before.
    Weakens { was: StandingDto, is: StandingDto },
}

/// What a line of the engine wins.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(crate) enum GainDto {
    Piece {
        role: RoleDto,
        /// Where it stands before the line begins, if that is worth saying.
        square: Option<String>,
    },
    /// A piece for another one that is worth less.
    Trade {
        pieces: TradeDto,
    },
    Pawns {
        count: u32,
    },
    /// A pawn promotes.
    Promotion,
    /// Only what the other side has just won.
    Back,
    /// Something else, such as two rooks for a queen.
    Material,
}

/// What is won, and for what.
#[derive(Debug, Clone, Copy, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) enum TradeDto {
    QueenForRook,
    QueenForBishop,
    QueenForKnight,
    RookForBishop,
    RookForKnight,
}

#[derive(Debug, Clone, Copy, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) enum StandingDto {
    Losing,
    Worse,
    Equal,
    Better,
    Winning,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TacticDto {
    motif: MotifDto,
    /// The piece that does it, where it stands after the move.
    by: PlacedDto,
    /// What it is aimed at. A pin and a skewer name the piece in front before the one behind it.
    targets: Vec<PlacedDto>,
    /// `false` for a pin that was there before, and that the move makes use of.
    is_new: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) enum MotifDto {
    Fork,
    Pin,
    Skewer,
    DiscoveredAttack,
    HangingPiece,
    MateThreat,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PlacedDto {
    role: RoleDto,
    square: String,
}

/// A piece, by its letter.
#[derive(Debug, Clone, Copy, Serialize, Type)]
pub(crate) enum RoleDto {
    #[serde(rename = "p")]
    Pawn,
    #[serde(rename = "n")]
    Knight,
    #[serde(rename = "b")]
    Bishop,
    #[serde(rename = "r")]
    Rook,
    #[serde(rename = "q")]
    Queen,
    #[serde(rename = "k")]
    King,
}

impl From<&Explanation> for ExplanationDto {
    fn from(explanation: &Explanation) -> Self {
        match explanation {
            Explanation::AllowsMate {
                moves,
                was_threatened,
                ..
            } => Self::AllowsMate {
                moves: *moves,
                was_threatened: *was_threatened,
            },
            Explanation::MissesMate { moves } => Self::MissesMate { moves: *moves },
            Explanation::Stalemates => Self::Stalemates,
            Explanation::Allows { tactic, gain, .. } => Self::Allows {
                tactic: tactic.as_ref().map(Into::into),
                gain: (*gain).into(),
            },
            Explanation::Misses { tactic, gain } => Self::Misses {
                tactic: tactic.as_ref().map(Into::into),
                gain: (*gain).into(),
            },
            Explanation::Weakens { was, is, .. } => Self::Weakens {
                was: (*was).into(),
                is: (*is).into(),
            },
        }
    }
}

impl From<Standing> for StandingDto {
    fn from(standing: Standing) -> Self {
        match standing {
            Standing::Losing => Self::Losing,
            Standing::Worse => Self::Worse,
            Standing::Equal => Self::Equal,
            Standing::Better => Self::Better,
            Standing::Winning => Self::Winning,
        }
    }
}

impl From<Gain> for GainDto {
    fn from(gain: Gain) -> Self {
        match gain {
            Gain::Piece { role, square } => Self::Piece {
                role: role.into(),
                square: square.map(|square| square.to_string()),
            },
            Gain::Trade { won, lost } => {
                let pieces = match (won, lost) {
                    (Role::Queen, Role::Rook) => TradeDto::QueenForRook,
                    (Role::Queen, Role::Bishop) => TradeDto::QueenForBishop,
                    (Role::Queen, Role::Knight) => TradeDto::QueenForKnight,
                    (Role::Rook, Role::Bishop) => TradeDto::RookForBishop,
                    (Role::Rook, Role::Knight) => TradeDto::RookForKnight,
                    // Other trades win nothing by themselves.
                    _ => return Self::Material,
                };
                Self::Trade { pieces }
            }
            Gain::Pawns(count) => Self::Pawns { count },
            Gain::Promotion => Self::Promotion,
            Gain::Back => Self::Back,
            Gain::Material => Self::Material,
        }
    }
}

impl From<&Tactic> for TacticDto {
    fn from(tactic: &Tactic) -> Self {
        Self {
            motif: match tactic.motif {
                Motif::Fork => MotifDto::Fork,
                Motif::Pin => MotifDto::Pin,
                Motif::Skewer => MotifDto::Skewer,
                Motif::DiscoveredAttack => MotifDto::DiscoveredAttack,
                Motif::HangingPiece => MotifDto::HangingPiece,
                Motif::MateThreat => MotifDto::MateThreat,
            },
            by: tactic.by.into(),
            targets: tactic.targets.iter().copied().map(Into::into).collect(),
            is_new: tactic.is_new,
        }
    }
}

impl From<Placed> for PlacedDto {
    fn from(placed: Placed) -> Self {
        Self {
            role: placed.role.into(),
            square: placed.square.to_string(),
        }
    }
}

impl From<Role> for RoleDto {
    fn from(role: Role) -> Self {
        match role {
            Role::Pawn => Self::Pawn,
            Role::Knight => Self::Knight,
            Role::Bishop => Self::Bishop,
            Role::Rook => Self::Rook,
            Role::Queen => Self::Queen,
            Role::King => Self::King,
        }
    }
}

#[cfg(test)]
mod tests {
    use chesson_core::shakmaty::Square;
    use serde_json::json;

    use super::*;

    // Verifies: FR-REV-07
    #[test]
    fn an_explanation_goes_to_the_page_as_it_is() {
        let placed = |role, square| Placed { role, square };
        let sent = |explanation: Explanation| {
            serde_json::to_value(ExplanationDto::from(&explanation)).unwrap()
        };
        let fork = Tactic {
            motif: Motif::Fork,
            by: placed(Role::Knight, Square::C7),
            targets: vec![
                placed(Role::King, Square::E8),
                placed(Role::Rook, Square::A8),
            ],
            is_new: true,
        };
        assert_eq!(
            sent(Explanation::Allows {
                reply: "b5c7".to_owned(),
                tactic: Some(fork),
                gain: Gain::Piece {
                    role: Role::Rook,
                    square: None
                },
            }),
            json!({
                "kind": "allows",
                "tactic": {
                    "motif": "fork",
                    "by": { "role": "n", "square": "c7" },
                    "targets": [
                        { "role": "k", "square": "e8" },
                        { "role": "r", "square": "a8" },
                    ],
                    "isNew": true,
                },
                "gain": { "kind": "piece", "role": "r", "square": null },
            })
        );
        let (won, lost) = (Role::Queen, Role::Bishop);
        let (role, square) = (Role::Knight, Some(Square::F6));
        let gains = [
            (
                Gain::Piece { role, square },
                json!({ "kind": "piece", "role": "n", "square": "f6" }),
            ),
            (
                Gain::Trade { won, lost },
                json!({ "kind": "trade", "pieces": "queenForBishop" }),
            ),
            (Gain::Pawns(2), json!({ "kind": "pawns", "count": 2 })),
            (Gain::Promotion, json!({ "kind": "promotion" })),
            (Gain::Back, json!({ "kind": "back" })),
            (Gain::Material, json!({ "kind": "material" })),
        ];
        for (gain, expected) in gains {
            let sent = sent(Explanation::Misses { tactic: None, gain });
            assert_eq!(
                sent,
                json!({ "kind": "misses", "tactic": null, "gain": expected })
            );
        }
        assert_eq!(
            sent(Explanation::AllowsMate {
                moves: 2,
                reply: "a8b8".to_owned(),
                was_threatened: true,
            }),
            json!({ "kind": "allowsMate", "moves": 2, "wasThreatened": true })
        );
        let weakens = Explanation::Weakens {
            was: Standing::Equal,
            is: Standing::Losing,
            reply: None,
        };
        assert_eq!(
            sent(weakens),
            json!({ "kind": "weakens", "was": "equal", "is": "losing" })
        );
        assert_eq!(
            sent(Explanation::Stalemates),
            json!({ "kind": "stalemates" })
        );
        assert_eq!(
            sent(Explanation::MissesMate { moves: 1 }),
            json!({ "kind": "missesMate", "moves": 1 })
        );
    }
}
