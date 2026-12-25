---
requirements:
  - FR-IMP-01
  - FR-IMP-02
  - FR-IMP-03
  - FR-IMP-04
  - FR-IMP-05
  - FR-IMP-10
  - FR-IMP-11
  - FR-IMP-13
  - FR-APP-07
  - FR-APP-08
  - FR-DAT-08
  - NFR-SEC-02
  - NFR-SEC-03
  - NFR-PRIV-01
  - NFR-PRIV-04
  - NFR-REL-06
  - NFR-LEG-05
  - NFR-COMP-04
  - NFR-USE-07
  - UF-02
---

# Online import

A player types their Chess.com and Lichess names once. All their games arrive in the background, the newest first, and
stay current by themselves. A panel shows what runs in the background, and lets the player pause, resume, cancel and
retry it. This is the online half of UF-02.

## Requirements covered

| ID | Acceptance criteria this slice meets | Test that proves it |
| --- | --- | --- |
| FR-IMP-01 | 1,000 Chess.com games are all stored, and the server never sees two requests at once | Sync against a mock server that counts open requests |
| FR-IMP-02 | 1,000 Lichess games are all stored; the next sync asks only for later ones | Sync against a mock server; the query of the second sync |
| FR-IMP-03, NFR-SEC-03 | A Lichess token is only in the system's keychain | Search of every file of the app for a marker token, after syncs with it and a refusal |
| FR-IMP-04 | Sync at start and every 6 hours; without new games only 304 answers | Mock server that answers by ETag; schedule test with a fake clock |
| FR-IMP-05 | With "rapid only", blitz games are skipped and counted | Sync with filters |
| FR-IMP-10 | A linked account's name counts as the player's own | Side of the player in the games list after a sync |
| FR-IMP-11 | A 429 with `Retry-After: 60` waits 60 seconds, then goes on | Mock server and a fake clock |
| FR-IMP-13 | After a restart in the middle, finished months and games are not requested again | Sync stopped after some requests, then a new one with the same library |
| FR-APP-07 | Jobs show progress; a cancelled one stops within 2 seconds; a failed one has a reason and Retry | Job runner tests, stories of the panel |
| FR-APP-08 | One notification for a job of over 30 seconds that ends while the window is unfocused | Rule tested; shown by hand on each system |
| FR-DAT-08 | Every host is listed with its purpose; Offline blocks all requests | Client test: no connection while offline |
| NFR-SEC-02 | Requests go only to listed hosts, over verified TLS | Client tests: other hosts and a bad certificate are refused |
| NFR-PRIV-04 | Logs have no tokens and stay in 5 files of at most 10 MB | Log writer tests |
| NFR-REL-06 | Jobs go on after a restart | As FR-IMP-13, and the same for files |
| NFR-COMP-04 | A change of the sites' APIs opens an issue within a day | Nightly workflow against the live sites |

## Flow, screens and states

1. **Settings > Your profile**, and the import window, have a field for a name at Chess.com and at Lichess. The name is
   checked with one request: found, not found, or the site can't be reached.
2. Before the first import the player can choose filters: time controls, rated or casual, and a date range. Variants
   are always skipped.
3. The games arrive in the background. The jobs panel shows each account with games stored, the total and the time left.
4. A message tells when it is done: "1,240 games imported, 3 skipped", with Details. Syncs that run by themselves
   end without one.
5. Later syncs run at start and every 6 hours. The interval can be changed or turned off. Each account shows when it
   was last synced, because Chess.com's data can be 12 hours old. The first sync of an account is the player's to start:
   once cancelled, it stays so, also after a restart, until they press Sync.

An account can be: never synced, syncing, waiting ("Waiting 60 s for Chess.com"), up to date, paused, or failed with
the reason, Retry, Edit and Remove. Removing an account keeps its games. Editing can change the name, for a player who
has another one at the site now, and the filters. After either, all games of the account are looked through again.

| Adding an account | Settings |
| --- | --- |
| ![Adding an account](../screenshots/account-add-light.png) | ![Accounts in Settings](../screenshots/settings-light.png) |

## How a sync works

**Chess.com** has one archive per month. The list of months is read first, then the months from the newest to the
oldest, strictly one request at a time (C-7). A month is finished once it was read two days or more after its end,
because the data can be a day old. A finished month is never requested again. The others are requested with their
`ETag`, so an unchanged one costs a 304.

**Lichess** sends games as a stream, sorted by when they started. It is read in pages of 300, about 12 seconds each.

- The first sync reads from the newest game to the oldest. After each page the library keeps the start time of its
  last game, so a sync that was interrupted goes on from there with `until`.
- Later syncs read with `since`, from the last game that was read to the newest.
- Correspondence games end long after they start, when later games were read long ago. So the stream is asked for games
  that are still being played, too. Their ids are kept, and each later sync asks which of them have ended and fetches
  those one by one. An unfinished game is never imported, because Chesson must not help with it.

**Time** is taken from the sites' answers, since the computer's clock may be wrong.

**Waiting.** After a 429 the sync waits as long as `Retry-After` says, and at least a minute. Without that header, and
after a 5xx or a lost connection, it waits a minute, then twice as long each time, up to 30 minutes. After ten
failures in a row it gives up with the reason, until Retry or the next automatic sync. How long a site wants to be
left alone holds for everything the app asks it: the other accounts there, a sync that was paused and goes on, and
looking up a name, which then says that the site is busy. After a restart the first answer tells it again.

Games go through the same steps as those of a file (`crates/import`): the same checks, the same rule for duplicates,
and the same report.

## Jobs

An import or a sync is a job (ADR 0016). File imports run one after another, and so do the accounts of one site. A job
goes on where it was when it is resumed or retried, and after a restart:

- An import keeps how many games of which file it has stored. If the file has changed, it is read from its start, and
  games that are there already are not doubled.
- A sync keeps finished months and the last stored game with the account, as described above.

**The panel** lists every job in the order they were added, with how far it is and how long it still takes, by its speed
since it was started. A job under way has Pause and Cancel, a paused one Resume and Cancel, a failed one its reason and
Retry. Ended jobs stay until the player removes them, a new import begins, or the app is closed. Failed ones stay after
a restart, too.

While a job runs, is paused or has failed, the rail and the sidebar have a **Jobs** button above Settings. The bottom bar
has no room for it, so there a dot on Settings tells, and Settings always has a way to the panel. The command palette
has one as well. The icon of the button is a ring that fills as the jobs get on, in steps of 5%. An icon that turned
all the time kept the page drawing, for up to a whole core without a graphics card
([#141](https://github.com/Shumini/Chesson/issues/141)).

![The ring of the Jobs button, light and dark](../screenshots/jobs-ring.png)

![The jobs panel](../screenshots/jobs-light.png)

**Notifications** come from the system when a job of more than 30 seconds is done or fails while no window of Chesson
is in front (ADR 0017). They can be turned off in Settings. Seeing them
on real computers is [#87](https://github.com/Shumini/Chesson/issues/87).

**Offline** is a switch in Settings under Network and background, below the list of hosts. Rust reads it before the
first job runs, so nothing is sent after a restart either. Turning it on ends the requests under way, and their syncs
wait, which the jobs panel and the account say. Turning it off lets them go on. While it is on, the rail and the sidebar
say so, and that leads to the switch.

![Background work and the network in Settings](../screenshots/settings-network-light.png)

## The token for Lichess

Lichess sends anyone's games at 25 a second, and 60 a second to their owner. So a player with a Lichess account can add
a personal token below their accounts in Settings. It is optional, and the row is there only with such an account. The
token needs none of Lichess's permissions, and the window says so.

- Lichess is asked first whether it knows the token. Only then is it kept.
- The token is in the system's keychain and in the memory of the running app, and nowhere else (ADR 0020). The library
  notes only that there is one, so that players without one are never asked to unlock a keychain. The page can hand a
  token to Rust, but never gets one back.
- `crates/net` sends it to Lichess only. When Lichess refuses it, the request is repeated without it, and so are all
  later ones. The games still come, and Settings says that the token no longer works.
- If the keychain is locked, missing or can't be read, Settings gives the reason, with Try again and Remove. Syncs go on
  without the token.
- A backup of the library has no token in it. Erasing all data (FR-DAT-06) has to delete the entry in the keychain as
  well, which is part of the slice that builds it.

On phones there is no keychain yet: [#90](https://github.com/Shumini/Chesson/issues/90).

| The token in Settings | Adding a token |
| --- | --- |
| ![The token in Settings](../screenshots/settings-token-light.png) | ![Adding a token](../screenshots/token-add-light.png) |

## Logs

The app writes what it does to `chesson.log` in the system's folder for logs: starts with the version and the system,
crashes, jobs that begin, end or fail, and for each request the site, the status and how long it took. Names of players
and addresses of requests are left out. The file is closed at 10 MB, and the four before it are kept. Before a line is
written, anything that looks like a token or a key is removed (ADR 0019). Nothing sends the logs anywhere.

## The nightly check

`.github/workflows/sites.yml` runs the tests in `crates/online/tests/live.rs` every night. They ask both sites for a few
games of players that the sites name in their own documentation, and look for everything a sync relies on. When a
site is busy, they wait as the app does, at most four times, because the computers of GitHub share their addresses with
others. When a test fails, an issue is opened, or the open one stays. No player's own data is involved.

## Edge cases

- A name that no longer exists (404, 410) fails that account only. The others go on.
- A month that is listed but missing (404) is named in the report, and asked for again by the next sync.
- A game that the player deleted from the library is left out of later syncs. Importing it from a file brings it back.
- A redirect is followed on the same site only. Chess.com sends one when a player has changed their name.
- Changing the filters starts the account's sync afresh. Games that are already stored are found again, not doubled.
  A sync that is under way starts over, and one whose account is removed ends.
- A game whose data has an unexpected form is named in the report, and the others are stored. If that holds for a
  whole answer, the site has changed: the sync fails with the reason, and nothing counts as read.
- A certificate that the system doesn't trust, or a redirect to another host, fails at once, because waiting doesn't
  help.
- A month or stream that breaks off keeps what was stored. The rest is requested again.
- A full disk stops the sync with a clear message. Nothing is marked as read before it is stored.
- Two accounts on one site take turns. Accounts on different sites run side by side.

## Out of scope

- Reviews of the 20 newest games after an import (UF-02 step 3): the review slice.
- The welcome screen (UF-01): the first-run slice. It uses the same account fields.
- Puzzle downloads: [rated-puzzles.md](rated-puzzles.md), with the client and the jobs of this one.

## Plan

At most five pull requests, in this order:

1. **`net` and `online` (new crates, ADR 0015):** the client with its list of hosts, and the sync of both sites
   against mock servers. `store` gets accounts and what was read of each.
2. **`jobs` (new crate, ADR 0016):** runs jobs one after another per site, with pause, resume, cancel, retry and progress. File
   imports become jobs too, and go on after a restart.
3. **UI:** accounts and filters in Settings and in the import window, and automatic sync.
4. **UI:** the jobs panel, notifications, and the Network page with the Offline switch.
5. **Lichess token** in the keychain, logs, and the nightly check of the live sites.
