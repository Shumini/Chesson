//! Chess.com's Published-Data API: one archive of games per month (FR-IMP-01, FR-IMP-04).

use chesson_core::Speed;
use chesson_import::Cancel;
use chesson_net::{Client, Request, Site};
use chesson_store::Account;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use time::{Date, Duration, Month, OffsetDateTime};

use crate::{Fetched, Filters, OnlineError, Run, filters::Facts, progress_of};

const SITE: Site = Site::ChessCom;
const JSON: &str = "application/json";
/// The site's data can be a day old, so a month is only complete some time after its end.
const SETTLED: Duration = Duration::days(2);

/// What was fetched of an account.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Fetches {
    /// The version of the list of months.
    etag: Option<String>,
    /// Every month with games, the oldest first.
    months: Vec<Archive>,
}

/// One month of games.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Archive {
    year: i32,
    month: u8,
    /// The version that is in the library.
    etag: Option<String>,
    /// It is in the library and can't change any more, so it is never asked for again.
    complete: bool,
}

impl Archive {
    /// The archive at an address like `https://api.chess.com/pub/player/ann/games/2026/12`.
    fn at(url: &str) -> Option<Self> {
        let mut parts = url.rsplit('/');
        let archive = Self {
            month: parts.next()?.parse().ok()?,
            year: parts.next()?.parse().ok()?,
            etag: None,
            complete: false,
        };
        archive.days().map(|_| archive)
    }

    /// Its first day and that of the month after it.
    fn days(&self) -> Option<(Date, Date)> {
        let month = Month::try_from(self.month).ok()?;
        let first = Date::from_calendar_date(self.year, month, 1).ok()?;
        let next = first.checked_add(Duration::days(i64::from(month.length(self.year))))?;
        Some((first, next))
    }

    fn was_settled(&self, at: OffsetDateTime) -> bool {
        self.days()
            .is_some_and(|(_, next)| at >= next.midnight().assume_utc() + SETTLED)
    }

    fn is_wanted(&self, filters: &Filters) -> bool {
        self.days().is_some_and(|(first, next)| {
            filters.from.is_none_or(|from| next > from) && filters.to.is_none_or(|to| first <= to)
        })
    }
}

#[derive(Deserialize)]
struct Player {
    username: String,
    url: Option<String>,
}

#[derive(Deserialize)]
struct Archives {
    archives: Vec<String>,
}

#[derive(Deserialize)]
struct Games {
    games: Vec<Value>,
}

#[derive(Deserialize)]
struct Game {
    #[serde(default)]
    url: String,
    pgn: Option<String>,
    rules: Option<String>,
    rated: Option<bool>,
    time_control: Option<String>,
    end_time: Option<i64>,
}

impl From<Game> for Fetched {
    fn from(game: Game) -> Self {
        let ended = game.end_time.map(OffsetDateTime::from_unix_timestamp);
        Self {
            link: link(&game.url),
            pgn: game.pgn,
            variant: game.rules.is_some_and(|rules| rules != "chess"),
            facts: Facts {
                speed: game.time_control.as_deref().and_then(Speed::of),
                rated: game.rated,
                day: ended.and_then(Result::ok).map(OffsetDateTime::date),
            },
        }
    }
}

/// The address of a game, if it is one at the site. The player can open it, so nothing else will do.
fn link(url: &str) -> String {
    if url.starts_with("https://www.chess.com/") {
        url.to_owned()
    } else {
        String::new()
    }
}

pub(crate) fn find_player(
    client: &Client,
    name: &str,
    cancel: &Cancel,
) -> Result<Option<String>, OnlineError> {
    let path = format!("/pub/player/{}", name.to_ascii_lowercase());
    let answer = client
        .get(Request::new(SITE, &path, JSON), &|| cancel.is_cancelled())
        .map_err(|e| OnlineError::from_net(SITE, e))?;
    match answer.status {
        200 => {}
        404 | 410 => return Ok(None),
        status => {
            let reason = format!("it answered with error {status}");
            return Err(OnlineError::Site { site: SITE, reason });
        }
    }
    let player: Player =
        serde_json::from_slice(&answer.body).map_err(|e| OnlineError::unreadable(SITE, &e))?;
    // The name itself comes in lower case. The address of the player's page has it as they write it.
    let shown = player
        .url
        .as_deref()
        .and_then(|url| url.rsplit('/').next())
        .filter(|shown| shown.eq_ignore_ascii_case(&player.username))
        .map(str::to_owned);
    Ok(Some(shown.unwrap_or(player.username)))
}

impl Run<'_> {
    pub(crate) fn chesscom(
        &mut self,
        account: &Account,
        filters: &Filters,
    ) -> Result<(), OnlineError> {
        let games = format!("/pub/player/{}/games", account.name.to_ascii_lowercase());
        let mut fetches: Fetches = progress_of(account);
        self.list_months(account, &games, &mut fetches)?;

        // The newest first, so that the player can start with those.
        let wanted: Vec<usize> = (0..fetches.months.len())
            .rev()
            .filter(|&i| fetches.months[i].is_wanted(filters))
            .collect();
        self.report.progress.of = Some(wanted.len() as u64);
        self.report.progress.done = wanted
            .iter()
            .filter(|&&i| fetches.months[i].complete)
            .count() as u64;
        self.tell();
        for i in wanted {
            if !fetches.months[i].complete {
                self.month(&games, filters, &mut fetches.months[i])?;
                self.save(account, &fetches)?;
                self.report.progress.done += 1;
                self.tell();
            }
        }
        Ok(())
    }

    /// Asks which months have games, and adds the new ones.
    fn list_months(
        &mut self,
        account: &Account,
        games: &str,
        fetches: &mut Fetches,
    ) -> Result<(), OnlineError> {
        let request = Request::new(SITE, &format!("{games}/archives"), JSON);
        let answer = self.ask(&request.unless(fetches.etag.clone()))?;
        match answer.status {
            200 => {}
            304 => return Ok(()),
            _ => {
                return Err(OnlineError::NoSuchPlayer {
                    site: SITE,
                    name: account.name.clone(),
                });
            }
        }
        let listed: Archives =
            serde_json::from_slice(&answer.body).map_err(|e| OnlineError::unreadable(SITE, &e))?;
        for archive in listed.archives.iter().filter_map(|url| Archive::at(url)) {
            let key = (archive.year, archive.month);
            let place = fetches
                .months
                .binary_search_by_key(&key, |known| (known.year, known.month));
            if let Err(place) = place {
                fetches.months.insert(place, archive);
            }
        }
        fetches.etag = answer.etag;
        self.save(account, &*fetches)
    }

    /// Stores the games of a month, unless they are the same as last time.
    fn month(
        &mut self,
        games: &str,
        filters: &Filters,
        archive: &mut Archive,
    ) -> Result<(), OnlineError> {
        let month = format!("{}/{:02}", archive.year, archive.month);
        let request = Request::new(SITE, &format!("{games}/{month}"), JSON);
        let answer = self.ask(&request.unless(archive.etag.clone()))?;
        match answer.status {
            200 => {
                let games: Games = serde_json::from_slice(&answer.body)
                    .map_err(|e| OnlineError::unreadable(SITE, &e))?;
                let link = |game: &Value| Some(link(game.get("url")?.as_str()?));
                let games: Vec<Game> = self.read_games(SITE, games.games, link)?;
                let games = games.into_iter().map(Fetched::from).collect();
                self.store(SITE, filters, games)?;
                archive.etag = answer.etag;
            }
            304 => {}
            // The other months are still worth reading. The next sync asks for this one again.
            status => {
                let reason = format!("{} answered with error {status}", SITE.name());
                self.problem(month, reason);
                return Ok(());
            }
        }
        archive.complete = answer.date.is_some_and(|date| archive.was_settled(date));
        Ok(())
    }
}

#[cfg(test)]
mod tests;
