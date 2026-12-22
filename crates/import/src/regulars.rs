//! Finds the players who may be the person importing, so that the app can ask "Is this you?" (FR-IMP-10).

use std::collections::HashMap;

use chesson_store::plain_name;

use crate::Regular;

/// Nobody is a regular in fewer games than this.
const MIN_GAMES: u64 = 5;
/// A regular plays in one of this many games, or more. A player's own export passes that easily. In a collection of
/// other people's games nobody does.
const ONE_IN: u64 = 5;

/// How many games each player has.
#[derive(Debug, Default)]
pub(crate) struct Players(HashMap<String, Regular>);

impl Players {
    pub(crate) fn add(&mut self, name: String) {
        self.0
            .entry(plain_name(&name))
            .or_insert(Regular { name, games: 0 })
            .games += 1;
    }

    pub(crate) fn regulars(self, games: u64) -> Vec<Regular> {
        let mut regulars: Vec<_> = self
            .0
            .into_values()
            .filter(|player| player.games >= MIN_GAMES && player.games * ONE_IN >= games)
            .collect();
        regulars.sort_by(|a, b| b.games.cmp(&a.games).then_with(|| a.name.cmp(&b.name)));
        regulars
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Verifies: FR-IMP-10
    #[test]
    fn the_owner_of_an_export_is_found_under_all_their_names() {
        let mut players = Players::default();
        for i in 0..30 {
            players.add(if i < 20 { "Lindqvist, Anna" } else { "anna77" }.to_owned());
            players.add(format!("Rival {i}"));
        }
        players.add("ANNA LINDQVIST".to_owned());
        let regulars: Vec<_> = players
            .regulars(31)
            .into_iter()
            .map(|player| (player.name, player.games))
            .collect();
        assert_eq!(
            regulars,
            [
                ("Lindqvist, Anna".to_owned(), 21),
                ("anna77".to_owned(), 10)
            ]
        );
    }

    #[test]
    fn a_collection_and_a_handful_of_games_have_none() {
        let mut players = Players::default();
        for i in 0..100 {
            players.add(format!("Master {}", i % 10));
        }
        assert_eq!(players.regulars(100), []);
        let mut players = Players::default();
        for _ in 0..4 {
            players.add("Anna".to_owned());
        }
        assert_eq!(players.regulars(4), []);
    }
}
