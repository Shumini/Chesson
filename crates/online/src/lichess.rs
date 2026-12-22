//! Lichess's export of a player's games, one JSON object per line (FR-IMP-02).
//!
//! The first sync reads from the newest game to the oldest, later ones from where the last one ended. Both ask for
//! pages, because a long stream that breaks off would start over. The site sorts games by when they started, and tells
//! of those still being played. Their ids are kept until they end.

use std::collections::{BTreeSet, HashSet};

use chesson_core::Speed;
use chesson_import::Cancel;
use chesson_net::{Client, Request, Site};
use chesson_store::Account;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use time::{Date, OffsetDateTime};

use crate::{Fetched, Filters, OnlineError, Run, ask::ask_once, filters::Facts, progress_of};

const SITE: Site = Site::Lichess;
const JSON: &str = "application/json";
const LINES: &str = "application/x-ndjson";
/// Without a token the site sends 25 games a second, so a page takes about 12 seconds. With the player's own token
/// they are 60 a second.
pub(crate) const PAGE: usize = 300;
const WITH_PGN: &str = "pgnInJson=true&clocks=true&opening=true";

/// What was fetched of an account. Times are the site's, in milliseconds.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Fetches {
    /// Every game that started before `after` was read.
    read_all: bool,
    /// While the first sync is under way: the next page has games that started before this.
    before: Option<i64>,
    /// How many games the first sync has read, and how many there were.
    read: u64,
    of: Option<u64>,
    /// Later syncs ask for games that started from this time on.
    after: Option<i64>,
    /// Games that were still being played.
    open: BTreeSet<String>,
}

#[derive(Deserialize)]
struct User {
    username: String,
    #[serde(default)]
    disabled: bool,
    count: Option<Count>,
}

#[derive(Deserialize)]
struct Count {
    all: Option<u64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Game {
    id: String,
    created_at: i64,
    status: String,
    rated: Option<bool>,
    variant: Option<String>,
    speed: Option<String>,
    clock: Option<Clock>,
    pgn: Option<String>,
}

#[derive(Deserialize)]
struct Clock {
    initial: i64,
    increment: i64,
}

impl Game {
    fn is_open(&self) -> bool {
        matches!(&*self.status, "created" | "started")
    }

    fn is_aborted(&self) -> bool {
        self.status == "aborted"
    }
}

impl From<Game> for Fetched {
    fn from(game: Game) -> Self {
        let started = OffsetDateTime::from_unix_timestamp(game.created_at / 1000);
        let speed = match game.clock {
            Some(clock) => Speed::of(&format!("{}+{}", clock.initial, clock.increment)),
            None => (game.speed.as_deref() == Some("correspondence")).then_some(Speed::Daily),
        };
        Self {
            link: link(&game.id),
            pgn: game.pgn,
            // `fromPosition` is standard chess from a position of the players' choice.
            variant: game
                .variant
                .is_some_and(|v| v != "standard" && v != "fromPosition"),
            facts: Facts {
                speed,
                rated: game.rated,
                day: started.ok().map(OffsetDateTime::date),
            },
        }
    }
}

/// The user, or `None` when there is none, or they closed their account.
fn read_user(status: u16, body: &[u8]) -> Result<Option<User>, OnlineError> {
    match status {
        200 => {
            let user: User =
                serde_json::from_slice(body).map_err(|e| OnlineError::unreadable(SITE, &e))?;
            Ok((!user.disabled).then_some(user))
        }
        404 | 410 => Ok(None),
        status => Err(OnlineError::Site {
            site: SITE,
            reason: format!("it answered with error {status}"),
        }),
    }
}

pub(crate) fn find_player(
    client: &Client,
    name: &str,
    cancel: &Cancel,
) -> Result<Option<String>, OnlineError> {
    let request = Request::new(SITE, &format!("/api/user/{name}"), JSON);
    let answer = ask_once(client, request, cancel)?;
    Ok(read_user(answer.status, &answer.body)?.map(|user| user.username))
}

impl Run<'_> {
    pub(crate) fn lichess(
        &mut self,
        account: &Account,
        filters: &Filters,
    ) -> Result<(), OnlineError> {
        let mut fetches: Fetches = progress_of(account);
        if fetches.read_all {
            self.close_open_games(account, filters, &mut fetches)?;
            self.newer_games(account, filters, &mut fetches)
        } else {
            self.all_games(account, filters, &mut fetches)
        }
    }

    /// The first sync, from the newest game to the oldest.
    fn all_games(
        &mut self,
        account: &Account,
        filters: &Filters,
        fetches: &mut Fetches,
    ) -> Result<(), OnlineError> {
        if fetches.of.is_none() {
            let request = Request::new(SITE, &format!("/api/user/{}", account.name), JSON);
            let answer = self.ask(&request)?;
            let user = read_user(answer.status, &answer.body)?;
            let user = user.ok_or_else(|| no_such_player(account))?;
            // The site doesn't say how many games there are between two days.
            let all_days = filters.from.is_none() && filters.to.is_none();
            fetches.of = user.count.and_then(|count| count.all).filter(|_| all_days);
        }
        self.report.done = fetches.read;
        self.report.of = fetches.of;
        self.tell();

        let until = filters.to.and_then(Date::next_day).map(start_of);
        let mut seen = HashSet::new();
        while !fetches.read_all {
            let before = fetches.before.or(until);
            let since = filters.from.map(start_of);
            let (page, full) = self.page(account, "dateDesc", since, before)?;
            let (newest, oldest) = (first_start(&page), last_start(&page));
            let page = without(&mut seen, page);
            let fresh = !page.is_empty();
            fetches.read += page.len() as u64;
            self.take(filters, page, fetches)?;

            fetches.after = fetches.after.or(newest.map(|start| start + 1));
            // One more, because several games can start at once. If they fill the page, there is no getting past them.
            fetches.before = oldest.map(|start| if fresh { start + 1 } else { start });
            fetches.read_all = !full;
            self.save(account, &*fetches)?;
            self.report.done = fetches.read;
            self.tell();
        }
        Ok(())
    }

    /// Later syncs, from the last game that was read to the newest.
    fn newer_games(
        &mut self,
        account: &Account,
        filters: &Filters,
        fetches: &mut Fetches,
    ) -> Result<(), OnlineError> {
        let until = filters.to.and_then(Date::next_day).map(start_of);
        let mut seen = HashSet::new();
        loop {
            let after = fetches.after.or(filters.from.map(start_of));
            if after
                .zip(until)
                .is_some_and(|(after, until)| after >= until)
            {
                return Ok(());
            }
            let (page, full) = self.page(account, "dateAsc", after, until)?;
            let newest = last_start(&page);
            let page = without(&mut seen, page);
            let fresh = !page.is_empty();
            let read = page.len() as u64;
            self.take(filters, page, fetches)?;

            // As above. After the last page, later games are later.
            let past = i64::from(!full || !fresh);
            fetches.after = newest.map(|start| start + past).or(fetches.after);
            self.save(account, &*fetches)?;
            self.report.done += read;
            self.tell();
            if !full {
                return Ok(());
            }
        }
    }

    /// Fetches the games that were being played at an earlier sync and have ended since.
    fn close_open_games(
        &mut self,
        account: &Account,
        filters: &Filters,
        fetches: &mut Fetches,
    ) -> Result<(), OnlineError> {
        if fetches.open.is_empty() {
            return Ok(());
        }
        let path = format!(
            "/api/games/user/{}?ongoing=true&finished=false&moves=false",
            account.name
        );
        let still_open: HashSet<String> = self
            .lines(account, &path)?
            .iter()
            .filter_map(|game| Some(game.get("id")?.as_str()?.to_owned()))
            .collect();
        let ended: Vec<String> = fetches
            .open
            .iter()
            .filter(|&id| !still_open.contains(id))
            .cloned()
            .collect();
        for id in ended {
            let path = format!("/game/export/{id}?{WITH_PGN}");
            let answer = self.ask(&Request::new(SITE, &path, JSON))?;
            // The site deletes games that nobody made a move in.
            if answer.status == 200 {
                match serde_json::from_slice(&answer.body) {
                    Ok(game) => self.take(filters, vec![game], fetches)?,
                    // The next sync asks for it again.
                    Err(e) => {
                        let reason = OnlineError::unreadable(SITE, &e).to_string();
                        self.problem(link(&id), reason);
                        self.tell();
                        continue;
                    }
                }
            }
            fetches.open.remove(&id);
            self.save(account, &*fetches)?;
            self.tell();
        }
        Ok(())
    }

    /// Stores the games that have ended, and notes the others for later: Chesson must not help with those.
    fn take(
        &mut self,
        filters: &Filters,
        games: Vec<Game>,
        fetches: &mut Fetches,
    ) -> Result<(), OnlineError> {
        let mut ended = Vec::new();
        for game in games {
            if game.is_open() {
                // The id becomes part of an address.
                if game.id.bytes().all(|b| b.is_ascii_alphanumeric()) {
                    fetches.open.insert(game.id);
                }
            } else if !game.is_aborted() {
                ended.push(Fetched::from(game));
            }
        }
        self.store(SITE, filters, ended)
    }

    /// Up to [`PAGE`] games, of those that started from `since` on and before `until`, and whether there may be more.
    fn page(
        &mut self,
        account: &Account,
        sort: &str,
        since: Option<i64>,
        until: Option<i64>,
    ) -> Result<(Vec<Game>, bool), OnlineError> {
        let mut path = format!(
            "/api/games/user/{}?max={PAGE}&sort={sort}&ongoing=true&{WITH_PGN}",
            account.name
        );
        for (name, time) in [("since", since), ("until", until)] {
            if let Some(time) = time {
                path = format!("{path}&{name}={time}");
            }
        }
        let games = self.lines(account, &path)?;
        let full = games.len() >= PAGE;
        let link = |game: &Value| Some(link(game.get("id")?.as_str()?));
        Ok((self.read_games(SITE, games, link)?, full))
    }

    fn lines(&mut self, account: &Account, path: &str) -> Result<Vec<Value>, OnlineError> {
        let answer = self.ask(&Request::new(SITE, path, LINES))?;
        if answer.status != 200 {
            return Err(no_such_player(account));
        }
        answer
            .body
            .split(|&b| b == b'\n')
            .filter(|line| !line.trim_ascii().is_empty())
            .map(|line| serde_json::from_slice(line).map_err(|e| OnlineError::unreadable(SITE, &e)))
            .collect()
    }
}

/// The games of a page that weren't in the one before it, whose ids are `seen`.
fn without(seen: &mut HashSet<String>, page: Vec<Game>) -> Vec<Game> {
    let ids = page.iter().map(|game| game.id.clone()).collect();
    let before = std::mem::replace(seen, ids);
    let is_new = |game: &Game| !before.contains(&game.id);
    page.into_iter().filter(is_new).collect()
}

/// Where people see a game.
fn link(id: &str) -> String {
    format!("https://lichess.org/{id}")
}

fn no_such_player(account: &Account) -> OnlineError {
    OnlineError::NoSuchPlayer {
        site: SITE,
        name: account.name.clone(),
    }
}

/// When a day starts, in the site's time.
fn start_of(day: Date) -> i64 {
    day.midnight().assume_utc().unix_timestamp() * 1000
}

fn first_start(page: &[Game]) -> Option<i64> {
    page.first().map(|game| game.created_at)
}

fn last_start(page: &[Game]) -> Option<i64> {
    page.last().map(|game| game.created_at)
}

#[cfg(test)]
mod tests;
