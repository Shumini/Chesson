//! A tree of moves that a player works on, with a way back.

use crate::{CoreError, GameTree, MoveId};

/// How many changes can be undone.
const UNDO_LIMIT: usize = 100;

/// The analysis on the board: a tree, and what it was before each change.
#[derive(Debug, Clone, Default)]
pub struct Study {
    now: State,
    before: Vec<(State, MoveId)>,
    /// How many analyses were loaded so far.
    loaded: u32,
    /// The game that is reviewed, from its start position. Its moves stay as they are.
    game: Vec<MoveId>,
}

#[derive(Debug, Clone, Default)]
struct State {
    tree: GameTree,
    analysis: u32,
}

impl Study {
    /// The analysis that was open when the app was closed. What came before it can't be undone any more.
    pub fn reopened(tree: GameTree) -> Self {
        Self {
            now: State { tree, analysis: 1 },
            loaded: 1,
            ..Self::default()
        }
    }

    /// A game to review. Side lines can be added to it and changed, but not the game itself.
    pub fn of_game(tree: GameTree) -> Self {
        Self {
            game: tree.main_line(),
            now: State { tree, analysis: 0 },
            ..Self::default()
        }
    }

    /// The tree as it is now.
    pub fn tree(&self) -> &GameTree {
        &self.now.tree
    }

    /// Tells analyses apart: each one that is loaded gets another number, and keeps it through every change and undo.
    pub fn analysis(&self) -> u32 {
        self.now.analysis
    }

    /// Changes the tree. `at` is where the player is, and where an undo leads back to. A change that fails or changes
    /// nothing leaves everything as it was.
    ///
    /// # Errors
    /// Fails if the change does, or if it would delete or replace a move of the game that is reviewed.
    pub fn change<T>(
        &mut self,
        at: MoveId,
        change: impl FnOnce(&mut GameTree) -> Result<T, CoreError>,
    ) -> Result<T, CoreError> {
        let mut tree = self.now.tree.clone();
        let done = change(&mut tree)?;
        if !tree.main_line().starts_with(&self.game) {
            return Err(CoreError::MoveOfTheGame);
        }
        if tree != self.now.tree {
            let analysis = self.now.analysis;
            self.replace(at, State { tree, analysis });
        }
        Ok(done)
    }

    /// Puts another analysis in the place of this one, which an undo brings back. No game is reviewed from then on.
    pub fn load(&mut self, at: MoveId, tree: GameTree) {
        self.game.clear();
        self.loaded += 1;
        let analysis = self.loaded;
        self.replace(at, State { tree, analysis });
    }

    fn replace(&mut self, at: MoveId, state: State) {
        if self.before.len() == UNDO_LIMIT {
            self.before.remove(0);
        }
        let before = std::mem::replace(&mut self.now, state);
        self.before.push((before, at));
    }

    /// Whether there is a change to undo.
    pub fn can_undo(&self) -> bool {
        !self.before.is_empty()
    }

    /// Takes the last change back. Returns where the player was then, or `None` if there is nothing to undo.
    pub fn undo(&mut self) -> Option<MoveId> {
        let (state, at) = self.before.pop()?;
        self.now = state;
        Some(at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Verifies: FR-APP-14
    #[test]
    fn every_change_can_be_undone() {
        let mut study = Study::default();
        let e4 = study
            .change(MoveId::START, |tree| tree.play(MoveId::START, "e4"))
            .unwrap();
        let e5 = study.change(e4, |tree| tree.play(e4, "e5")).unwrap();
        let whole = study.tree().clone();
        assert_eq!(whole.moves().count(), 3);
        assert!(study.can_undo());
        study.change(e5, |tree| tree.delete(e4)).unwrap();
        assert_eq!(study.tree().moves().count(), 1);
        assert_eq!(study.undo(), Some(e5));
        assert_eq!(study.tree(), &whole);

        // Neither a move that is there already nor a wrong one is a change.
        study.change(e4, |tree| tree.play(e4, "e5")).unwrap();
        assert!(study.change(e4, |tree| tree.play(e4, "e4")).is_err());
        assert_eq!(study.undo(), Some(e4));
        assert_eq!(study.undo(), Some(MoveId::START));
        assert!(!study.can_undo());
        assert_eq!(study.undo(), None);
    }

    // Verifies: FR-APP-11
    #[test]
    fn a_reopened_analysis_is_the_first_one() {
        let mut tree = GameTree::default();
        tree.play(MoveId::START, "e4").unwrap();
        let mut study = Study::reopened(tree.clone());
        assert_eq!(study.tree(), &tree);
        assert!(!study.can_undo());

        let reopened = study.analysis();
        study.load(MoveId::START, GameTree::default());
        assert_ne!(study.analysis(), reopened);
        study.undo();
        assert_eq!(study.analysis(), reopened);
        assert_eq!(study.tree(), &tree);
    }

    #[test]
    fn an_undo_brings_the_analysis_before_back() {
        let mut study = Study::default();
        let first = study.analysis();
        study.load(MoveId::START, GameTree::from_text("1. e4 *").unwrap().tree);
        let second = study.analysis();
        assert_ne!(second, first);
        let e4 = MoveId(1);
        study.change(e4, |tree| tree.comment(e4, "Good")).unwrap();
        assert_eq!(study.analysis(), second);
        study.undo();
        study.undo();
        assert_eq!(study.analysis(), first);
        study.load(MoveId::START, GameTree::default());
        assert!(![first, second].contains(&study.analysis()));
    }

    // Verifies: FR-REV-09
    #[test]
    fn the_game_itself_stays_as_it_was() {
        let tree = GameTree::from_pgn("1. e4 e5 (1... c5 2. Nf3) 2. Nf3 *");
        let mut study = Study::of_game(tree.unwrap().tree);
        let game = study.tree().main_line();
        let [_, e4, e5, nf3] = game[..] else {
            panic!("{game:?}");
        };
        let c5 = study.tree().get(e4).unwrap().children[1];
        let refused = Err(CoreError::MoveOfTheGame);
        assert_eq!(study.change(e4, |tree| tree.delete(nf3)), refused);
        assert_eq!(
            study.change(e4, |tree| tree.make_main_line(c5)),
            Err(CoreError::MoveOfTheGame)
        );
        assert_eq!(
            study.change(e4, |tree| tree.promote(c5)),
            Err(CoreError::MoveOfTheGame)
        );
        assert!(!study.can_undo());

        // Side lines are the player's, and so is what comes after the end.
        let d6 = study.change(e4, |tree| tree.play(e4, "d6")).unwrap();
        study.change(d6, |tree| tree.promote(d6)).unwrap();
        assert_eq!(study.tree().get(e4).unwrap().children, [e5, d6, c5]);
        study.change(d6, |tree| tree.delete(c5)).unwrap();
        let after = study.change(nf3, |tree| tree.play(nf3, "Nc6")).unwrap();
        study.change(after, |tree| tree.delete(after)).unwrap();
        while study.undo().is_some() {}
        assert_eq!(study.tree().main_line(), game);
    }
}
