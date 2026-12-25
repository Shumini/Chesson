//! What makes two games the same (FR-IMP-08). The rules are in `docs/specs/game-library.md`.

use chesson_core::ParsedGame;

/// What the store compares to find a game it already has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Identity {
    /// The game's id at the site it was played on, with the site's name in front.
    pub(crate) site_id: Option<String>,
    /// When the game started, `YYYY-MM-DDTHH:MM:SSZ`.
    pub(crate) started_at: Option<String>,
    /// Hash of the players, the date, the start position and the moves.
    pub(crate) content_key: [u8; 16],
}

impl Identity {
    pub(crate) fn of(game: &ParsedGame) -> Self {
        let mut key = Fnv128::default();
        for tag in ["White", "Black"] {
            key.field(plain_name(player(game, tag)).as_bytes());
        }
        key.field(date(game).unwrap_or_default().as_bytes());
        key.field(&game.start_key.to_le_bytes());
        for ply in &game.moves {
            key.field(ply.uci.as_bytes());
        }
        Self {
            site_id: site_id(game),
            started_at: started_at(game),
            content_key: key.0.to_be_bytes(),
        }
    }
}

/// The player's name from the `White` or `Black` tag, or `?` when it is missing or empty.
pub(crate) fn player<'a>(game: &'a ParsedGame, tag: &str) -> &'a str {
    game.header(tag)
        .filter(|name| !name.trim().is_empty())
        .unwrap_or("?")
}

/// As much of the date as is known, such as `1987-??-??`.
fn date(game: &ParsedGame) -> Option<String> {
    played_on(game).or_else(|| {
        ["UTCDate", "Date"]
            .iter()
            .filter_map(|tag| game.header(tag))
            .find(|date| date.contains(|c: char| c.is_ascii_digit()))
            .map(plain_date)
    })
}

/// The date the game was played, `YYYY-MM-DD`, when it is fully known.
pub(crate) fn played_on(game: &ParsedGame) -> Option<String> {
    ["UTCDate", "Date"]
        .iter()
        .find_map(|tag| iso_date(game.header(tag)?))
}

/// The date with dashes, and with the zeros that some programs leave out.
fn plain_date(tag: &str) -> String {
    let parts = tag.trim().split(['.', '/', '-']);
    let padded: Vec<_> = parts.map(|part| format!("{part:0>2}")).collect();
    padded.join("-")
}

fn iso_date(tag: &str) -> Option<String> {
    let date = plain_date(tag);
    // Some programs write zeros for what they don't know.
    let known = has_shape(&date, "0000-00-00")
        && ("01"..="12").contains(&&date[5..7])
        && ("01"..="31").contains(&&date[8..]);
    known.then_some(date)
}

fn started_at(game: &ParsedGame) -> Option<String> {
    let date = iso_date(game.header("UTCDate")?)?;
    let time = game.header("UTCTime")?.trim();
    has_shape(time, "00:00:00").then(|| format!("{date}T{time}Z"))
}

/// Whether `text` has a digit wherever `shape` has a zero, and is the same everywhere else.
fn has_shape(text: &str, shape: &str) -> bool {
    text.len() == shape.len()
        && text.bytes().zip(shape.bytes()).all(|(b, s)| {
            if s == b'0' {
                b.is_ascii_digit()
            } else {
                b == s
            }
        })
}

/// How names are compared: without case and spacing, and with `Last, First` as `First Last`.
pub fn plain_name(name: &str) -> String {
    let name = name.to_lowercase();
    let in_order = match name.split_once(',') {
        Some((last, first)) => format!("{first} {last}"),
        None => name,
    };
    in_order.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn site_id(game: &ParsedGame) -> Option<String> {
    // A bare `GameId` tag doesn't say which site or program numbered the game.
    ["Site", "Link"]
        .iter()
        .find_map(|tag| site_id_in_url(game.header(tag)?))
}

fn site_id_in_url(url: &str) -> Option<String> {
    let (_, address) = url.trim().split_once("://")?;
    let address = address.split(['?', '#']).next()?;
    let mut parts = address.split('/');
    let host = parts.next()?.to_ascii_lowercase();
    let path: Vec<&str> = parts.filter(|part| !part.is_empty()).collect();
    match (host.trim_start_matches("www."), path.as_slice()) {
        // A player's own link has four more characters, and a link can name the side to look from.
        ("lichess.org", [id] | [id, "white" | "black"]) => {
            let id = match id.len() {
                12 => id.get(..8)?,
                _ => id,
            };
            is_lichess_id(id).then(|| format!("lichess:{id}"))
        }
        // Live and daily games are numbered separately.
        (
            "chess.com",
            ["game", kind @ ("live" | "daily"), id] | [kind @ ("live" | "daily"), "game", id],
        ) if !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()) => {
            Some(format!("chesscom:{kind}/{id}"))
        }
        _ => None,
    }
}

fn is_lichess_id(id: &str) -> bool {
    // Pages of the site with names as long as a game id.
    const PAGES: [&str; 3] = ["analysis", "training", "practice"];
    id.len() == 8 && id.bytes().all(|b| b.is_ascii_alphanumeric()) && !PAGES.contains(&id)
}

/// The 128-bit FNV-1a hash. It is stored, so it has to give the same value in every version of the app, which the
/// hashers of the standard library don't promise.
pub(crate) struct Fnv128(pub(crate) u128);

impl Default for Fnv128 {
    fn default() -> Self {
        Self(0x6c62_272e_07bb_0142_62b8_2175_6295_c58d)
    }
}

impl Fnv128 {
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 =
                (self.0 ^ u128::from(b)).wrapping_mul(0x0000_0000_0100_0000_0000_0000_0000_013b);
        }
    }

    /// The length comes first, so that two fields never read as one.
    pub(crate) fn field(&mut self, bytes: &[u8]) {
        self.write(&(bytes.len() as u64).to_le_bytes());
        self.write(bytes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn site_ids_come_from_the_links_that_sites_write() {
        for (url, id) in [
            ("https://lichess.org/AbCd1234", Some("lichess:AbCd1234")),
            (
                "https://lichess.org/AbCd1234/black#12",
                Some("lichess:AbCd1234"),
            ),
            ("https://lichess.org/AbCd1234wxyz", Some("lichess:AbCd1234")),
            ("https://lichess.org/analysis", None),
            ("https://lichess.org/study/AbCd1234/EfGh5678", None),
            (
                "https://www.chess.com/game/live/123",
                Some("chesscom:live/123"),
            ),
            (
                "https://www.chess.com/live/game/123",
                Some("chesscom:live/123"),
            ),
            (
                "https://www.chess.com/game/daily/123?x=1",
                Some("chesscom:daily/123"),
            ),
            ("https://example.org/AbCd1234", None),
            ("Chess.com", None),
            ("Wijk aan Zee NED", None),
        ] {
            assert_eq!(site_id_in_url(url).as_deref(), id, "{url}");
        }
    }

    #[test]
    fn names_are_compared_without_case_spacing_and_order() {
        assert_eq!(plain_name("Carlsen,  Magnus"), "magnus carlsen");
        assert_eq!(plain_name(" MAGNUS Carlsen "), "magnus carlsen");
        assert_eq!(plain_name("Carlsen,"), "carlsen");
    }

    #[test]
    fn unknown_dates_and_times_are_left_out() {
        assert_eq!(iso_date("2026.12.01").as_deref(), Some("2026-12-01"));
        assert_eq!(iso_date("2026.1.5").as_deref(), Some("2026-01-05"));
        assert_eq!(iso_date("2026.12.??"), None);
        assert_eq!(iso_date("2026.00.00"), None);
        assert_eq!(iso_date("2026.13.01"), None);
        assert_eq!(iso_date("last week"), None);
    }

    #[test]
    fn the_hash_never_changes() {
        // Published FNV-1a test values.
        let hash = |text: &str| {
            let mut hash = Fnv128::default();
            hash.write(text.as_bytes());
            hash.0
        };
        assert_eq!(hash("a"), 0xd228_cb69_6f1a_8caf_7891_2b70_4e4a_8964);
        assert_eq!(hash("foobar"), 0x343e_1662_793c_64bf_6f0d_3597_ba44_6f18);
    }
}
