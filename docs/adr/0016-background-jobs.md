# ADR 0016: Background jobs

Date: 2026-12-22. Status: accepted.

## Context

Imports, syncs, and later analysis and puzzle downloads take minutes. The player sees them in one panel, where each can
be paused, resumed, cancelled and retried (FR-APP-07). Every one goes on after a restart without redoing finished work
(NFR-REL-06), and a crash in one never takes the app down (NFR-REL-02).

## Decision

`crates/jobs` (`chesson-jobs`) keeps one list of jobs. A job has a task, which says what to do, and a report, which says
what was done so far. Both are plain data.

- **Lanes.** A task names its lane. Jobs in a lane run one after another, and lanes run side by side. File imports have
  one lane and each chess site has one, so a site never gets two requests at once.
- **Threads.** Each running job has a thread and a library connection of its own, as imports do (ADR 0014). Its code is
  an ordinary blocking function that gets a signal to stop.
- **Restart.** A job that isn't done is a row in the library: its task, its state and its report as JSON. The report is
  saved every two seconds while the job runs. After a restart the task gets the last report and goes on from there. What
  it stored after that is found again and not doubled.
- **Stopping.** Pausing and cancelling send the same signal. A paused job keeps its row, a cancelled one doesn't. The
  row changes at once, not when the job has stopped, so that closing the app in between doesn't undo what the player
  asked for.
- **Failing.** An error or a panic ends that job only. It stays in the list with the reason until it is retried or
  removed.
- **Adding twice.** A task that is already in the list isn't added again, so the sync that starts every six hours
  can't pile up behind a slow one.

A task and a report that this version can't read were written by a newer one. The row is left alone.

## Alternatives

- An async runtime with a job library: the work is blocking anyway (SQLite, move checking), and such libraries expect
  a server.
- One table per kind of job: more schema for rows that live minutes, and a migration for each new kind.

## Consequences

- A new kind of background work is a new case of `Work`, with a lane and a report that it can go on from.
- Tasks and reports are a file format. When one changes, old rows must still be readable. A report that isn't makes its
  job start over, which does no harm.
