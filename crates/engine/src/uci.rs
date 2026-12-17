//! Parsing of engine-to-GUI UCI lines.

use serde::Serialize;

/// Engine score from the point of view of the side to move.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
pub enum Score {
    Cp(i32),
    /// Mate in N moves; negative when the side to move gets mated.
    /// `Mate(0)` means the side to move is already checkmated.
    Mate(i32),
}

impl Score {
    /// The same score from White's point of view.
    ///
    /// Values come from the engine, so the flip saturates instead of
    /// overflowing on `i32::MIN`. `Mate(0)` has no sign to flip: keep the side
    /// to move alongside it to know who is mated.
    #[must_use]
    pub fn for_white(self, white_to_move: bool) -> Self {
        if white_to_move {
            return self;
        }
        match self {
            Self::Cp(cp) => Self::Cp(cp.saturating_neg()),
            Self::Mate(n) => Self::Mate(n.saturating_neg()),
        }
    }
}

/// Whether a score is exact or only a bound from an aspiration window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum Bound {
    #[default]
    Exact,
    Lower,
    Upper,
}

/// One `info` line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Info {
    pub depth: Option<u32>,
    pub seldepth: Option<u32>,
    pub multipv: Option<u32>,
    pub score: Option<Score>,
    pub bound: Bound,
    pub nodes: Option<u64>,
    pub nps: Option<u64>,
    pub time_ms: Option<u64>,
    pub hashfull: Option<u32>,
    pub pv: Vec<String>,
    /// Free text from `info string ...`.
    pub string: Option<String>,
}

/// A parsed line from the engine. Unknown lines are ignored by callers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineLine {
    Id { key: String, value: String },
    Option { name: String },
    UciOk,
    ReadyOk,
    Info(Info),
    BestMove { mv: String, ponder: Option<String> },
    Other(String),
}

/// Parse one line of engine output. Never fails: unrecognised input becomes [`EngineLine::Other`].
pub fn parse_line(line: &str) -> EngineLine {
    let line = line.trim();
    let mut words = line.split_whitespace();
    match words.next() {
        Some("uciok") => EngineLine::UciOk,
        Some("readyok") => EngineLine::ReadyOk,
        Some("id") => {
            let key = words.next().unwrap_or_default().to_owned();
            EngineLine::Id {
                key,
                value: words.collect::<Vec<_>>().join(" "),
            }
        }
        Some("option") => {
            // option name <name words...> type ...
            let rest: Vec<&str> = words.collect();
            let name = rest
                .iter()
                .skip_while(|w| **w != "name")
                .skip(1)
                .take_while(|w| **w != "type")
                .copied()
                .collect::<Vec<_>>()
                .join(" ");
            EngineLine::Option { name }
        }
        Some("bestmove") => {
            let mv = words.next().unwrap_or("(none)").to_owned();
            let ponder = match (words.next(), words.next()) {
                (Some("ponder"), Some(p)) => Some(p.to_owned()),
                _ => None,
            };
            EngineLine::BestMove { mv, ponder }
        }
        Some("info") => EngineLine::Info(parse_info(words)),
        _ => EngineLine::Other(line.to_owned()),
    }
}

fn parse_info<'a>(mut words: impl Iterator<Item = &'a str>) -> Info {
    let mut info = Info::default();
    while let Some(word) = words.next() {
        match word {
            "depth" => info.depth = words.next().and_then(|w| w.parse().ok()),
            "seldepth" => info.seldepth = words.next().and_then(|w| w.parse().ok()),
            "multipv" => info.multipv = words.next().and_then(|w| w.parse().ok()),
            "nodes" => info.nodes = words.next().and_then(|w| w.parse().ok()),
            "nps" => info.nps = words.next().and_then(|w| w.parse().ok()),
            "time" => info.time_ms = words.next().and_then(|w| w.parse().ok()),
            "hashfull" => info.hashfull = words.next().and_then(|w| w.parse().ok()),
            "score" => {
                info.score = match (words.next(), words.next().and_then(|w| w.parse().ok())) {
                    (Some("cp"), Some(v)) => Some(Score::Cp(v)),
                    (Some("mate"), Some(v)) => Some(Score::Mate(v)),
                    _ => None,
                };
            }
            "lowerbound" => info.bound = Bound::Lower,
            "upperbound" => info.bound = Bound::Upper,
            "pv" => {
                info.pv = words.by_ref().map(str::to_owned).collect();
            }
            "string" => {
                info.string = Some(words.by_ref().collect::<Vec<_>>().join(" "));
            }
            _ => {}
        }
    }
    info
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_stockfish_info_line() {
        let line = "info depth 22 seldepth 31 multipv 2 score cp -35 upperbound nodes 1234567 nps 1500000 hashfull 120 tbhits 0 time 823 pv e7e5 g1f3 b8c6";
        let EngineLine::Info(i) = parse_line(line) else {
            panic!("not info")
        };
        assert_eq!(i.depth, Some(22));
        assert_eq!(i.multipv, Some(2));
        assert_eq!(i.score, Some(Score::Cp(-35)));
        assert_eq!(i.bound, Bound::Upper);
        assert_eq!(i.time_ms, Some(823));
        assert_eq!(i.pv, ["e7e5", "g1f3", "b8c6"]);
    }

    #[test]
    fn parses_mate_bestmove_and_options() {
        let EngineLine::Info(i) = parse_line("info depth 5 score mate -3 pv a1a2") else {
            panic!()
        };
        assert_eq!(i.score, Some(Score::Mate(-3)));
        assert_eq!(
            parse_line("bestmove e2e4 ponder e7e5"),
            EngineLine::BestMove {
                mv: "e2e4".into(),
                ponder: Some("e7e5".into())
            }
        );
        assert_eq!(
            parse_line("option name Skill Level type spin default 20 min 0 max 20"),
            EngineLine::Option {
                name: "Skill Level".into()
            }
        );
        assert_eq!(
            parse_line("id name Stockfish 19"),
            EngineLine::Id {
                key: "name".into(),
                value: "Stockfish 19".into()
            }
        );
    }

    #[test]
    fn score_flips_for_black() {
        assert_eq!(Score::Cp(50).for_white(false), Score::Cp(-50));
        assert_eq!(Score::Mate(2).for_white(true), Score::Mate(2));
    }

    #[test]
    fn extreme_scores_flip_without_overflow() {
        let EngineLine::Info(i) = parse_line("info depth 1 score cp -2147483648 pv a2a3") else {
            panic!("not info")
        };
        assert_eq!(i.score, Some(Score::Cp(i32::MIN)));
        assert_eq!(Score::Cp(i32::MIN).for_white(false), Score::Cp(i32::MAX));
        assert_eq!(
            Score::Mate(i32::MIN).for_white(false),
            Score::Mate(i32::MAX)
        );
        assert_eq!(Score::Mate(0).for_white(false), Score::Mate(0));
    }

    #[test]
    fn junk_is_tolerated() {
        for l in [
            "",
            "   ",
            "info",
            "info depth",
            "info score cp",
            "bestmove",
            "garbage \u{0}",
        ] {
            let _ = parse_line(l);
        }
    }
}
