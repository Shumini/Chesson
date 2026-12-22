//! A tree of moves that a player works on, with a way back.

use crate::{CoreError, GameTree, MoveId};

/// How many changes can be undone.
const UNDO_LIMIT: usize = 100;

/// The analysis on the board: a tree, and what it was before each change.
#[derive(Debug, Clone, Default)]
pub struct Study {
    tree: GameTree,
    before: Vec<(GameTree, MoveId)>,
}

impl Study {
    /// The tree as it is now.
    pub fn tree(&self) -> &GameTree {
        &self.tree
    }

    /// Changes the tree. `at` is where the player is, and where an undo leads back to. A change that fails or changes
    /// nothing leaves everything as it was.
    ///
    /// # Errors
    /// Fails if the change does.
    pub fn change<T>(
        &mut self,
        at: MoveId,
        change: impl FnOnce(&mut GameTree) -> Result<T, CoreError>,
    ) -> Result<T, CoreError> {
        let mut tree = self.tree.clone();
        let done = change(&mut tree)?;
        if tree != self.tree {
            if self.before.len() == UNDO_LIMIT {
                self.before.remove(0);
            }
            self.before
                .push((std::mem::replace(&mut self.tree, tree), at));
        }
        Ok(done)
    }

    /// Whether there is a change to undo.
    pub fn can_undo(&self) -> bool {
        !self.before.is_empty()
    }

    /// Takes the last change back. Returns where the player was then, or `None` if there is nothing to undo.
    pub fn undo(&mut self) -> Option<MoveId> {
        let (tree, at) = self.before.pop()?;
        self.tree = tree;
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
}
