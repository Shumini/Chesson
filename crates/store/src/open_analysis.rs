//! The analysis that is open on the Analyze screen. It is kept with every change, so that closing the app loses nothing
//! (FR-APP-11).

use chesson_core::{CoreError, GameTree, MoveId};
use serde::{Deserialize, Serialize};

use crate::{AnalysisKey, Store, StoreError};

const SETTING: &str = "open_analysis";

/// The open analysis, and how the player looks at it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenAnalysis {
    /// Its moves.
    pub tree: GameTree,
    /// The move whose position is on the board.
    pub at: MoveId,
    /// Whether Black is at the bottom of the board.
    pub from_black: bool,
    /// The game in the library that it was opened from or saved as, if any.
    pub key: Option<AnalysisKey>,
    /// Whether that game has all of it.
    pub is_saved: bool,
}

/// How it is written. The numbers of the moves are those of a tree in memory, so the way to the move is kept instead.
#[derive(Serialize, Deserialize)]
struct Written {
    pgn: String,
    line: Vec<String>,
    says_result: bool,
    from_black: bool,
    key: Option<AnalysisKey>,
    is_saved: bool,
}

impl Store {
    /// Keeps the open analysis, in the place of the one before.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn keep_open_analysis(&mut self, open: &OpenAnalysis) -> Result<(), StoreError> {
        let written = Written {
            pgn: open.tree.to_pgn(),
            line: open.tree.line_to(open.at).unwrap_or_default(),
            says_result: open.tree.says_result(),
            from_black: open.from_black,
            key: open.key,
            is_saved: open.is_saved,
        };
        // Plain data can always be written as JSON.
        let text = serde_json::to_string(&written).unwrap_or_default();
        self.set_setting(SETTING, &text)
    }

    /// The analysis that was open last. `None` if there was none, or a newer version of the app wrote it in a way that
    /// this one can't read.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn open_analysis(&self) -> Result<Option<OpenAnalysis>, StoreError> {
        let text = self.setting(SETTING)?;
        let Some(text) = text else {
            return Ok(None);
        };
        let written = serde_json::from_str::<Written>(&text).map_err(|e| e.to_string());
        let open = written.and_then(|written| written.read().map_err(|e| e.to_string()));
        Ok(open
            .inspect_err(|e| tracing::warn!("the open analysis can't be read: {e}"))
            .ok())
    }
}

impl Written {
    fn read(self) -> Result<OpenAnalysis, CoreError> {
        let mut tree = GameTree::from_pgn(&self.pgn)?.tree;
        if !self.says_result {
            tree.forget_result();
        }
        Ok(OpenAnalysis {
            at: tree.follow(&self.line),
            tree,
            from_black: self.from_black,
            key: self.key,
            is_saved: self.is_saved,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Verifies: FR-APP-11
    #[test]
    fn the_open_analysis_comes_back_as_it_was() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.sqlite");
        let mut store = Store::open(&path).unwrap();
        assert_eq!(store.open_analysis().unwrap(), None);

        let text = "[White \"Ann\"]\n\n1. e4 { Good } e5 (1... c5 2. Nf3 (2. c3 d5)) 2. Nc3 *";
        let mut tree = GameTree::from_text(text).unwrap().tree;
        let (_, key) = store.save_analysis(None, &tree).unwrap();
        // A deleted move leaves a gap in the numbers, which the text doesn't have.
        let find = |tree: &GameTree, san: &str| {
            let mut moves = tree.moves();
            moves.find(|(_, mv)| mv.san == san).unwrap().0
        };
        tree.delete(find(&tree, "Nc3")).unwrap();
        let mut open = OpenAnalysis {
            at: find(&tree, "c3"),
            tree,
            from_black: true,
            key: Some(key),
            is_saved: false,
        };
        store.keep_open_analysis(&open).unwrap();
        drop(store);

        let mut store = Store::open(&path).unwrap();
        let back = store.open_analysis().unwrap().unwrap();
        assert_eq!(back.tree.to_pgn(), open.tree.to_pgn());
        assert_eq!(back.tree.get(back.at).unwrap().san, "c3");
        assert!(back.from_black && !back.is_saved);
        assert_eq!(back.key, Some(key));

        // Also an empty board, and one that was set up.
        for tree in [
            GameTree::default(),
            GameTree::from_fen("8/8/8/4k3/8/8/4P3/4K3 b - - 0 1").unwrap(),
        ] {
            open.at = MoveId::START;
            open.tree = tree;
            store.keep_open_analysis(&open).unwrap();
            let back = store.open_analysis().unwrap().unwrap();
            assert_eq!(back.tree.to_pgn(), open.tree.to_pgn());
            assert_eq!(back.at, MoveId::START);
        }

        // A result that only follows from the moves goes with them.
        for (tags, result) in [("", "*"), ("[Result \"1-0\"]\n\n", "1-0")] {
            let mate = format!("{tags}1. f3 e5 2. g4 Qh4# {result}");
            open.tree = GameTree::from_text(&mate).unwrap().tree;
            store.keep_open_analysis(&open).unwrap();
            let mut tree = store.open_analysis().unwrap().unwrap().tree;
            tree.delete(find(&tree, "Qh4#")).unwrap();
            assert_eq!(tree.result(), result);
        }
    }

    #[test]
    fn one_that_cannot_be_read_is_none() {
        let mut store = Store::open_in_memory().unwrap();
        store.set_setting(SETTING, "{\"moves\": []}").unwrap();
        assert_eq!(store.open_analysis().unwrap(), None);
    }
}
