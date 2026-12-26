use std::{
    path::PathBuf,
    sync::mpsc::{Receiver, channel},
};

use super::*;

/// Counts to `to`, one step at a time, once it gets a permit for each step.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Count {
    lane: u8,
    to: u32,
}

const FAILS_AT: u32 = 13;
const PANICS_AT: u32 = 17;

/// Steps that may be taken.
type Permits = Arc<Mutex<u32>>;

impl Task for Count {
    type Report = u32;
    type Tools = Permits;

    fn lane(&self) -> &'static str {
        ["a", "b"][usize::from(self.lane)]
    }

    fn progress(&self, &done: &u32) -> Option<Progress> {
        Some(Progress {
            done: done.into(),
            of: self.to.into(),
        })
    }

    fn run(
        &self,
        permits: &Permits,
        _: &mut Store,
        report: &mut u32,
        cancel: &Cancel,
        on_progress: &mut dyn FnMut(&u32),
    ) -> Finish {
        while *report < self.to {
            if cancel.is_cancelled() {
                return Finish::Stopped;
            }
            if *permits.lock().unwrap() == 0 {
                thread::sleep(Duration::from_millis(1));
                continue;
            }
            *permits.lock().unwrap() -= 1;
            *report += 1;
            on_progress(report);
            match *report {
                FAILS_AT => return Finish::Failed("thirteen".to_owned()),
                PANICS_AT => panic!("seventeen"),
                _ => {}
            }
        }
        Finish::Done
    }
}

struct Setup {
    path: PathBuf,
    permits: Permits,
    jobs: Jobs<Count>,
    changes: Receiver<Option<(i64, State, u32)>>,
    _dir: Option<tempfile::TempDir>,
}

impl Setup {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        Self::at(dir.path().join("library.sqlite"), Some(dir))
    }

    fn at(path: PathBuf, dir: Option<tempfile::TempDir>) -> Self {
        let permits = Permits::default();
        let (sender, changes) = channel();
        let library = path.clone();
        let jobs = Jobs::new(
            move || Store::open(&library),
            Arc::clone(&permits),
            move |change| {
                let _ = sender.send(match change {
                    Change::Updated(job) => Some((job.id, job.state.clone(), job.report)),
                    Change::Removed(_) => None,
                });
            },
        );
        Self {
            path,
            permits,
            jobs,
            changes,
            _dir: dir,
        }
    }

    fn add(&self, lane: u8, to: u32) -> i64 {
        self.jobs.add(Count { lane, to }, 0).unwrap()
    }

    fn allow(&self, steps: u32) {
        *self.permits.lock().unwrap() += steps;
    }

    /// Waits until the job is in this state, and returns its report.
    fn wait(&self, id: i64, state: &State) -> u32 {
        self.wait_for(id, |now, _| now == state)
    }

    fn wait_for(&self, id: i64, wanted: impl Fn(&State, u32) -> bool) -> u32 {
        loop {
            let change = self.changes.recv_timeout(Duration::from_secs(10)).unwrap();
            if let Some((changed, state, report)) = change
                && changed == id
                && wanted(&state, report)
            {
                return report;
            }
        }
    }

    fn states(&self) -> Vec<(State, u32)> {
        let jobs = self.jobs.list().into_iter();
        jobs.map(|job| (job.state, job.report)).collect()
    }

    fn saved(&self) -> usize {
        Store::open(&self.path).unwrap().saved_jobs().unwrap().len()
    }
}

// Verifies: FR-APP-07
#[test]
fn the_time_left_follows_from_the_speed_of_this_run() {
    let mut pace = Pace::default();
    let start = Instant::now();
    let mut left = |done, seconds| {
        let now = start + Duration::from_secs(seconds);
        pace.left(Progress { done, of: 1_000 }, now)
    };
    assert_eq!(left(400, 0), None, "nothing to go by yet");
    assert_eq!(left(410, 1), None, "too early to tell");
    // 100 in 10 seconds, whatever an earlier run did.
    assert_eq!(left(500, 10), Some(Duration::from_secs(50)));
    assert_eq!(left(1_000, 60), Some(Duration::ZERO));
}

// Verifies: FR-APP-07
#[test]
fn jobs_in_a_lane_take_turns_and_lanes_run_side_by_side() {
    let setup = Setup::new();
    let first = setup.add(0, 2);
    let second = setup.add(0, 3);
    let other = setup.add(1, 1);
    assert_eq!(
        setup.states(),
        [(State::Running, 0), (State::Queued, 0), (State::Running, 0)]
    );
    setup.allow(6);
    // They end in this order or with the other one in between.
    for (id, steps) in [(first, 2), (second, 3)] {
        assert_eq!(setup.wait(id, &State::Done), steps);
    }
    assert_eq!(setup.jobs.list().len(), 3);
    assert_eq!(setup.jobs.list()[2].id, other);
    let started = Instant::now();
    while setup.states()[2].0 != State::Done && started.elapsed() < Duration::from_secs(10) {
        thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(setup.saved(), 0, "nothing is left to do");
}

// Verifies: NFR-REL-08
#[test]
fn nothing_is_saved_in_a_library_that_was_given_up() {
    let setup = Setup::new();
    let running = setup.add(0, 5);
    let queued = setup.add(0, 6);
    let before = Store::open(&setup.path).unwrap().saved_jobs().unwrap();
    setup.allow(2);
    setup.wait_for(running, |_, steps| steps == 2);
    setup.jobs.give_up();
    setup.wait(running, &State::Paused);
    assert_eq!(setup.states(), [(State::Paused, 2), (State::Paused, 0)]);
    let after = Store::open(&setup.path).unwrap().saved_jobs().unwrap();
    assert_eq!(after, before);
    assert_eq!(after[1].id, queued);
}

// Verifies: FR-APP-07, NFR-USE-07
#[test]
fn a_job_is_paused_resumed_cancelled_and_retried_where_it_was() {
    let setup = Setup::new();
    let id = setup.add(0, 5);
    setup.allow(2);
    setup.wait_for(id, |_, steps| steps == 2);
    let started = Instant::now();
    setup.jobs.pause(id);
    assert_eq!(setup.wait(id, &State::Paused), 2);
    assert!(started.elapsed() < Duration::from_secs(2));

    // The next one doesn't wait for a paused job.
    let next = setup.add(0, 1);
    setup.allow(1);
    setup.wait(next, &State::Done);

    setup.jobs.resume(id);
    setup.allow(1);
    setup.wait_for(id, |_, steps| steps == 3);
    setup.jobs.cancel(id);
    assert_eq!(setup.wait(id, &State::Cancelled), 3);
    assert_eq!(setup.saved(), 0);

    setup.jobs.resume(id);
    assert_eq!(setup.saved(), 1);
    setup.allow(2);
    assert_eq!(setup.wait(id, &State::Done), 5);
}

// Verifies: FR-APP-07
#[test]
fn queued_jobs_can_be_paused_cancelled_and_removed() {
    let setup = Setup::new();
    let running = setup.add(0, 1);
    let ids = [2, 3, 4].map(|to| setup.add(0, to));
    setup.jobs.pause(ids[0]);
    setup.jobs.cancel(ids[1]);
    setup.jobs.remove(ids[2]);
    let states: Vec<_> = setup.states().into_iter().map(|(state, _)| state).collect();
    assert_eq!(states, [State::Running, State::Paused, State::Cancelled]);
    setup.allow(1);
    setup.wait(running, &State::Done);
    // A paused job is not started by the ones before it.
    assert_eq!(setup.states()[1].0, State::Paused);
    setup.jobs.cancel(ids[0]);
    assert_eq!(setup.states()[1].0, State::Cancelled);

    // Asked for things that make no sense, nothing changes.
    let before = setup.states();
    setup.jobs.pause(running);
    setup.jobs.cancel(running);
    setup.jobs.resume(running);
    setup.jobs.remove(999);
    assert_eq!(setup.states(), before);
}

// Verifies: FR-APP-07, NFR-REL-02
#[test]
fn a_failed_job_says_why_and_goes_on_when_retried() {
    let setup = Setup::new();
    let id = setup.add(0, 18);
    setup.allow(100);
    let failed = State::Failed("thirteen".to_owned());
    assert_eq!(setup.wait(id, &failed), 13);
    assert_eq!(setup.saved(), 1);

    // Adding it again is the same as a retry. This time it meets a bug.
    assert_eq!(setup.add(0, 18), id);
    let steps = setup.wait_for(
        id,
        |state, _| matches!(state, State::Failed(reason) if reason.contains("seventeen")),
    );
    assert_eq!(steps, 17, "what was done is kept");
    setup.jobs.remove_ended(|task| task.lane == 1);
    assert_eq!(setup.states().len(), 1);
    setup.jobs.remove_ended(|task| task.lane == 0);
    assert_eq!((setup.states().len(), setup.saved()), (0, 0));
}

#[test]
fn the_same_task_is_in_the_list_once() {
    let setup = Setup::new();
    let id = setup.add(0, 1);
    assert_eq!(setup.add(0, 1), id);
    setup.allow(1);
    setup.wait(id, &State::Done);
    let again = setup.add(0, 1);
    assert_ne!(again, id);
    assert_eq!(setup.states(), [(State::Running, 0)], "it counts from zero");
    setup.jobs.pause(again);
    setup.wait(again, &State::Paused);
    assert_eq!(setup.add(0, 1), again);
    assert_eq!(setup.states()[0].0, State::Paused, "the player paused it");
}

// Verifies: NFR-REL-06, FR-IMP-13
#[test]
fn unfinished_jobs_go_on_after_a_restart() {
    let setup = Setup::new();
    let running = setup.add(0, 4);
    let queued = setup.add(0, 5);
    let paused = setup.add(1, 6);
    setup.jobs.pause(paused);
    setup.wait(paused, &State::Paused);
    setup.allow(3);
    setup.wait_for(running, |_, steps| steps == 3);

    // The other list still runs, as the app does until the moment it is closed. Here it never gets another step.
    let store = &mut Store::open(&setup.path).unwrap();
    store.update_job(running, "\"queued\"", "3").unwrap();
    store.add_job("{\"new\":1}", "\"queued\"", "0").unwrap();
    let restarted = Setup::at(setup.path.clone(), None);
    restarted.jobs.load().unwrap();
    assert_eq!(
        restarted.states(),
        [(State::Running, 3), (State::Queued, 0), (State::Paused, 0)]
    );
    restarted.allow(1 + 5);
    assert_eq!(restarted.wait(running, &State::Done), 4);
    restarted.wait(queued, &State::Done);
    // The one that this version can't read stays for the version that can.
    assert_eq!(restarted.saved(), 2);
}

// Verifies: NFR-REL-06
#[test]
fn what_the_player_asked_for_holds_when_the_app_is_closed_at_once() {
    let setup = Setup::new();
    let saved_state = |id| {
        let saved = Store::open(&setup.path).unwrap().saved_jobs().unwrap();
        let job = saved.into_iter().find(|job| job.id == id);
        job.map(|job| job.state)
    };
    // The lock keeps the threads of the jobs from ending meanwhile.
    let permits = setup.permits.lock().unwrap();
    let paused = setup.add(0, 1);
    setup.jobs.pause(paused);
    let cancelled = setup.add(1, 1);
    setup.jobs.cancel(cancelled);
    assert_eq!(saved_state(cancelled), None);
    assert_eq!(saved_state(paused).unwrap(), "\"paused\"");

    // A pause doesn't bring back a cancelled job, but going on with it does. A removed one is gone for good.
    setup.jobs.pause(cancelled);
    assert_eq!(saved_state(cancelled), None);
    setup.jobs.resume(cancelled);
    assert!(saved_state(cancelled).is_some());
    setup.jobs.remove(paused);
    setup.jobs.resume(paused);
    assert_eq!(saved_state(paused), None);
    let again = setup.add(0, 1);
    assert_ne!(again, paused);
    drop(permits);
    setup.allow(2);
    setup.wait(again, &State::Done);
}

#[test]
fn a_job_is_restarted_whatever_it_does() {
    let setup = Setup::new();
    let id = setup.add(0, 2);
    let ended = || setup.jobs.list()[0].ended;
    // Stopped in the middle, it goes on with what its task makes of the report.
    setup.allow(1);
    setup.wait_for(id, |_, steps| steps == 1);
    setup.jobs.restart(id);
    setup.jobs.resume(id);
    setup.wait(id, &State::Queued);
    assert_eq!(ended(), None);
    setup.allow(1);
    setup.wait(id, &State::Done);
    assert_eq!(ended(), Some(1));
    // Done already, it runs once more.
    setup.jobs.restart(id);
    setup.wait(id, &State::Running);
    setup.wait(id, &State::Done);
    assert_eq!((ended(), setup.saved()), (Some(2), 0));

    let failing = setup.add(1, 13);
    setup.allow(13);
    setup.wait_for(failing, |state, _| matches!(state, State::Failed(_)));
    assert_eq!(setup.jobs.list()[1].ended, Some(3));
}

#[test]
fn a_job_restarted_while_it_takes_its_last_step_still_runs_again() {
    let setup = Setup::new();
    let id = setup.add(0, 1);
    setup.wait(id, &State::Running);
    let mut permits = setup.permits.lock().unwrap();
    // By now the job has asked whether to stop, and waits for its last permit.
    thread::sleep(Duration::from_millis(50));
    setup.jobs.restart(id);
    *permits = 1;
    drop(permits);
    setup.wait(id, &State::Queued);
    setup.wait(id, &State::Done);
    assert_eq!(setup.jobs.list()[0].ended, Some(1));
}

#[test]
fn a_job_that_runs_once_more_is_not_stopped_for_it() {
    let setup = Setup::new();
    let id = setup.add(0, 3);
    setup.allow(1);
    setup.wait_for(id, |_, steps| steps == 1);
    assert!(setup.jobs.run_once_more(id));
    setup.allow(1);
    setup.wait_for(id, |state, steps| *state == State::Running && steps == 2);
    setup.allow(1);
    setup.wait(id, &State::Queued);
    setup.wait(id, &State::Done);
    assert_eq!(setup.jobs.list()[0].ended, Some(1));
    // It is over, so whoever has more to do adds it again.
    assert!(!setup.jobs.run_once_more(id));
    assert_eq!(setup.jobs.list()[0].state, State::Done);
}

// Verifies: FR-APP-08
#[test]
fn the_time_a_job_takes_counts_over_its_pauses() {
    let setup = Setup::new();
    let took = || setup.jobs.list()[0].took;
    let id = setup.add(0, 13);
    setup.wait(id, &State::Running);
    assert_eq!(took(), None);
    thread::sleep(Duration::from_millis(30));
    setup.jobs.pause(id);
    setup.wait(id, &State::Paused);
    let first = took().unwrap();
    assert!(first >= Duration::from_millis(30));
    setup.jobs.resume(id);
    setup.allow(13);
    setup.wait_for(id, |state, _| matches!(state, State::Failed(_)));
    assert!(took().unwrap() > first);
    // A new try is work of its own: it has no time from before it was asked for, however slow the computer is.
    let asked = Instant::now();
    setup.jobs.resume(id);
    setup.wait(id, &State::Queued);
    setup.wait(id, &State::Done);
    let again = took().unwrap();
    assert!(again <= asked.elapsed());
}

#[test]
fn a_running_job_can_be_removed() {
    let setup = Setup::new();
    let id = setup.add(0, 1);
    setup.jobs.remove(id);
    setup.jobs.pause(id);
    while setup
        .changes
        .recv_timeout(Duration::from_secs(10))
        .unwrap()
        .is_some()
    {}
    assert_eq!(setup.states(), []);
    assert_eq!(setup.saved(), 0);
}

#[test]
fn a_library_that_does_not_open_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let setup = Setup::at(dir.path().to_owned(), None);
    assert!(setup.jobs.load().is_err());
    assert!(setup.jobs.add(Count { lane: 0, to: 1 }, 0).is_err());
    assert_eq!(setup.states(), []);
}
