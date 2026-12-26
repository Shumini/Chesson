//! The list of jobs, and the threads that run them.

use std::{
    any::Any,
    fmt::{self, Debug, Formatter},
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    thread,
    time::{Duration, Instant},
};

use chesson_identity::NAME;
use chesson_import::Cancel;
use chesson_store::{SavedJob, Store, StoreError};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use tracing::{info, warn};

/// How long a run has to be watched before its end can be told.
const WATCH: Duration = Duration::from_secs(3);
/// How often a running job is saved. After a crash it repeats at most this much.
const SAVE_EVERY: Duration = Duration::from_secs(2);

/// Something to do in the background.
pub trait Task: Debug + PartialEq + Serialize + DeserializeOwned + Send + Sync + 'static {
    /// What was done so far. It is saved with the job, so a task that goes on with it repeats nothing.
    type Report: Clone + Debug + Default + Serialize + DeserializeOwned + Send + Sync + 'static;
    /// What all tasks need, besides the library.
    type Tools: Send + Sync + 'static;

    /// Jobs in the same lane run one after another, jobs in different lanes side by side.
    fn lane(&self) -> &'static str;

    /// How far this report is, when that is known.
    fn progress(&self, report: &Self::Report) -> Option<Progress>;

    /// Whether it can be done now. One that can't stays queued and lets the others of its lane go first, until
    /// [`Jobs::go_on`].
    fn is_possible(&self, _tools: &Self::Tools) -> bool {
        true
    }

    /// Does the work, or the rest of it, and keeps `report` up to date. Calls `on_progress` now and then with it, and
    /// stops within two seconds of a cancel.
    fn run(
        &self,
        tools: &Self::Tools,
        store: &mut Store,
        report: &mut Self::Report,
        cancel: &Cancel,
        on_progress: &mut dyn FnMut(&Self::Report),
    ) -> Finish;
}

/// How much of a job is done. The parts are of whatever kind the task counts, such as games or months.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    /// The parts that are done.
    pub done: u64,
    /// All parts.
    pub of: u64,
}

/// How a task ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Finish {
    /// There is nothing left to do.
    Done,
    /// It was cancelled before it was done, or is no longer [possible](Task::is_possible).
    Stopped,
    /// It can't go on, for this reason.
    Failed(String),
}

/// What a job is doing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    /// Waits for the jobs before it, or until it is possible. Running jobs are saved as this, so that they start again after a restart.
    Queued,
    /// Is being done.
    Running,
    /// Waits until the player resumes it.
    Paused,
    /// Is done.
    Done,
    /// Was given up, for this reason.
    Failed(String),
    /// The player cancelled it.
    Cancelled,
}

impl State {
    /// Whether the job still has to go on by itself.
    pub fn is_active(&self) -> bool {
        matches!(self, Self::Queued | Self::Running)
    }

    /// Whether nothing is left that a restart should bring back.
    pub(crate) fn is_over(&self) -> bool {
        matches!(self, Self::Done | Self::Cancelled)
    }
}

/// A job in the list.
#[derive(Debug)]
pub struct Job<T: Task> {
    /// Tells it apart from every other job, also after a restart.
    pub id: i64,
    /// What to do.
    pub task: Arc<T>,
    /// What it is doing.
    pub state: State,
    /// What was done so far.
    pub report: T::Report,
    /// Counts the ends of all jobs since the app started, so that this one's last end can be told from the one before.
    /// `None` until it is done, fails or is cancelled.
    pub ended: Option<u64>,
    /// How long it has run since the app started, without the pauses. `None` until it has stopped once. A new try counts
    /// from zero.
    pub took: Option<Duration>,
    /// How much longer it runs, by its speed so far. `None` while that can't be told.
    pub left: Option<Duration>,
}

impl<T: Task> Job<T> {
    /// How far it is, when that is known.
    pub fn progress(&self) -> Option<Progress> {
        self.task.progress(&self.report)
    }

    fn new(id: i64, task: T, state: State, report: T::Report) -> Self {
        Self {
            id,
            task: Arc::new(task),
            state,
            report,
            ended: None,
            took: None,
            left: None,
        }
    }
}

impl<T: Task> Clone for Job<T> {
    fn clone(&self) -> Self {
        Self {
            id: self.id,
            task: Arc::clone(&self.task),
            state: self.state.clone(),
            report: self.report.clone(),
            ended: self.ended,
            took: self.took,
            left: self.left,
        }
    }
}

/// What happened to the list.
#[derive(Debug)]
pub enum Change<'a, T: Task> {
    /// A job is new, or has another state or report.
    Updated(&'a Job<T>),
    /// The job with this id is gone.
    Removed(i64),
}

/// The background jobs. Clones share the same list.
pub struct Jobs<T: Task>(Arc<Inner<T>>);

impl<T: Task> Clone for Jobs<T> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

type Open = dyn Fn() -> Result<Store, StoreError> + Send + Sync;
type OnChange<T> = dyn Fn(Change<'_, T>) + Send + Sync;

struct Inner<T: Task> {
    open: Box<Open>,
    tools: T::Tools,
    on_change: Box<OnChange<T>>,
    /// Held while the library is opened, which can take long. The list is not locked meanwhile.
    loading: Mutex<()>,
    list: Mutex<List<T>>,
}

struct List<T: Task> {
    /// `None` until the saved jobs were loaded.
    store: Option<Store>,
    entries: Vec<Entry<T>>,
    /// How many times a job has ended.
    ends: u64,
}

struct Entry<T: Task> {
    job: Job<T>,
    /// Stops the run that is under way. Each run has its own.
    cancel: Cancel,
    /// What becomes of the job once its run has stopped.
    then: Then,
    started: Instant,
    pace: Pace,
}

/// How fast a run gets on.
#[derive(Debug, Default)]
struct Pace(Option<(Instant, u64)>);

impl Pace {
    /// How long the rest takes at the speed since the first call. What was done before that doesn't count, because an
    /// earlier run did it.
    fn left(&mut self, Progress { done, of }: Progress, now: Instant) -> Option<Duration> {
        let (since, first) = *self.0.get_or_insert((now, done));
        let watched = now.saturating_duration_since(since);
        let gained = done.saturating_sub(first);
        if watched < WATCH || gained == 0 {
            return None;
        }
        let rest = u128::from(of.saturating_sub(done));
        let millis = watched.as_millis() * rest / u128::from(gained);
        u64::try_from(millis).ok().map(Duration::from_millis)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Then {
    /// It starts over, even if it was done.
    Again,
    Cancel,
    Pause,
    /// It goes on, unless it is done or has failed.
    Queue,
    Remove,
}

impl<T: Task> Debug for Jobs<T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let list = self.lock();
        let jobs = list.entries.iter().map(|e| (e.job.id, &e.job.state));
        f.debug_map().entries(jobs).finish()
    }
}

impl<T: Task> Jobs<T> {
    /// An empty list. `open` opens the library: once for the list, and once for each run. `on_change` is told of every
    /// change, in order. It must not call the jobs.
    pub fn new(
        open: impl Fn() -> Result<Store, StoreError> + Send + Sync + 'static,
        tools: T::Tools,
        on_change: impl Fn(Change<'_, T>) + Send + Sync + 'static,
    ) -> Self {
        Self(Arc::new(Inner {
            open: Box::new(open),
            tools,
            on_change: Box::new(on_change),
            loading: Mutex::default(),
            list: Mutex::new(List {
                store: None,
                entries: Vec::new(),
                ends: 0,
            }),
        }))
    }

    /// Goes on with the jobs that the last run of the app left.
    ///
    /// # Errors
    /// Fails if the library can't be read.
    pub fn load(&self) -> Result<(), StoreError> {
        self.loaded().map(drop)
    }

    /// Adds a job. If the list has one with the same task, that one is used again: as it is while it is unfinished,
    /// and from the start once it is done. Returns the job's id.
    ///
    /// # Errors
    /// Fails if the job can't be saved in the library.
    pub fn add(&self, task: T, report: T::Report) -> Result<i64, StoreError> {
        let mut list = self.loaded()?;
        if let Some(entry) = list.entries.iter_mut().find(|e| *e.job.task == task) {
            let id = entry.job.id;
            match entry.job.state {
                State::Queued | State::Paused => return Ok(id),
                // One that is being removed makes way for the new one.
                State::Running if entry.then == Then::Remove => {}
                State::Running => {
                    if entry.then == Then::Cancel {
                        entry.then = Then::Queue;
                        list.save(id);
                    }
                    return Ok(id);
                }
                State::Failed(_) => {
                    self.set(&mut list, id, State::Queued);
                    self.start_next(&mut list);
                    return Ok(id);
                }
                // The next one counts from zero.
                State::Done | State::Cancelled => self.forget(&mut list, id),
            }
        }
        let state = State::Queued;
        let store = list.store.as_mut();
        let id = store.map_or(Ok(0), |store| {
            // Tasks, states and reports are plain data, which can always be written as JSON.
            let [task, state, report] =
                [json(&task), json(&state), json(&report)].map(Option::unwrap_or_default);
            store.add_job(&task, &state, &report)
        })?;
        let job = Job::new(id, task, state, report);
        (self.0.on_change)(Change::Updated(&job));
        list.entries.push(Entry::new(job));
        self.start_next(&mut list);
        Ok(id)
    }

    /// Starts what is queued and has become possible.
    pub fn go_on(&self) {
        self.start_next(&mut self.lock());
    }

    /// Stops a job until it is resumed, also after a restart. Does nothing to one that isn't queued or running.
    pub fn pause(&self, id: i64) {
        self.stop(id, Then::Pause);
    }

    /// Lets a paused, failed or cancelled job go on where it was.
    pub fn resume(&self, id: i64) {
        let mut list = self.lock();
        let Some(entry) = list.entries.iter_mut().find(|e| e.job.id == id) else {
            return;
        };
        match entry.job.state {
            State::Running if matches!(entry.then, Then::Pause | Then::Cancel) => {
                entry.then = Then::Queue;
                list.save(id);
            }
            State::Paused | State::Failed(_) | State::Cancelled => {
                self.set(&mut list, id, State::Queued);
            }
            State::Running | State::Queued | State::Done => return,
        }
        self.start_next(&mut list);
    }

    /// Runs a job again, because what it works on has changed. One that is running is stopped first, and runs again even
    /// if it was about to end.
    pub fn restart(&self, id: i64) {
        let mut list = self.lock();
        let Some(entry) = list.entries.iter_mut().find(|e| e.job.id == id) else {
            return;
        };
        match entry.job.state {
            State::Running if entry.then == Then::Remove => {}
            State::Running => {
                entry.then = Then::Again;
                entry.cancel.cancel();
                list.save(id);
            }
            _ => {
                self.set(&mut list, id, State::Queued);
                self.start_next(&mut list);
            }
        }
    }

    /// Has a running job run again once it is done, because it may not see any more that there is more to do. It isn't
    /// stopped for that. Returns `false` and does nothing if the job isn't running, or is just being stopped.
    pub fn run_once_more(&self, id: i64) -> bool {
        let mut list = self.lock();
        let entry = list.entries.iter_mut().find(|e| e.job.id == id);
        let Some(entry) = entry.filter(|e| {
            e.job.state == State::Running && matches!(e.then, Then::Queue | Then::Again)
        }) else {
            return false;
        };
        entry.then = Then::Again;
        true
    }

    /// Stops a job for good. What it did stays, and so does its place in the list.
    pub fn cancel(&self, id: i64) {
        self.stop(id, Then::Cancel);
    }

    /// Takes a job off the list, and stops it if it is running.
    pub fn remove(&self, id: i64) {
        self.stop(id, Then::Remove);
    }

    /// Stops everything and closes the library without saving anything in it, because it is damaged. The jobs are saved
    /// as they were last, so they go on if the library is well again after a restart.
    pub fn give_up(&self) {
        let mut list = self.lock();
        list.store = None;
        let active = list.entries.iter().filter(|e| e.job.state.is_active());
        let ids: Vec<i64> = active.map(|e| e.job.id).collect();
        for id in ids {
            self.stop_in(&mut list, id, Then::Pause);
        }
    }

    /// Takes the jobs with such a task off the list that have ended, however they did.
    pub fn remove_ended(&self, which: impl Fn(&T) -> bool) {
        let mut list = self.lock();
        let ended = list.entries.iter().filter(|e| {
            let state = &e.job.state;
            (state.is_over() || matches!(state, State::Failed(_))) && which(&e.job.task)
        });
        let ids: Vec<i64> = ended.map(|e| e.job.id).collect();
        for id in ids {
            self.forget(&mut list, id);
        }
    }

    /// All jobs, in the order they were added.
    pub fn list(&self) -> Vec<Job<T>> {
        self.lock().entries.iter().map(|e| e.job.clone()).collect()
    }

    fn stop(&self, id: i64, then: Then) {
        self.stop_in(&mut self.lock(), id, then);
    }

    fn stop_in(&self, list: &mut List<T>, id: i64, then: Then) {
        let Some(entry) = list.entries.iter_mut().find(|e| e.job.id == id) else {
            return;
        };
        if entry.job.state == State::Running {
            entry.then = match entry.then {
                Then::Remove => Then::Remove,
                Then::Cancel if then == Then::Pause => Then::Cancel,
                _ => then,
            };
            // Its thread does the rest. The app may be closed before that, so what the player wants is saved now.
            entry.cancel.cancel();
            list.save(id);
            return;
        }
        let paused = entry.job.state == State::Paused;
        match then {
            Then::Remove => self.forget(list, id),
            Then::Pause if entry.job.state == State::Queued => {
                self.set(list, id, State::Paused);
            }
            Then::Cancel if paused || !entry.job.state.is_over() => {
                self.set(list, id, State::Cancelled);
            }
            _ => {}
        }
    }

    /// Changes a job's state, and saves it.
    fn set(&self, list: &mut List<T>, id: i64, state: State) {
        let Some(entry) = list.entries.iter_mut().find(|e| e.job.id == id) else {
            return;
        };
        match &state {
            // The reason is for the player, and may have a name in it. Whoever gives it logs it.
            State::Failed(_) => warn!(job = id, "failed"),
            state => info!(job = id, "is {state:?}"),
        }
        if state.is_over() || matches!(state, State::Failed(_)) {
            list.ends += 1;
            entry.job.ended = Some(list.ends);
        } else if entry.job.state != State::Running && entry.job.state != State::Paused {
            entry.job.took = None;
        }
        entry.job.state = state;
        entry.job.left = None;
        list.save(id);
        if let Some(entry) = list.entries.iter().find(|e| e.job.id == id) {
            (self.0.on_change)(Change::Updated(&entry.job));
        }
    }

    fn forget(&self, list: &mut List<T>, id: i64) {
        list.entries.retain(|e| e.job.id != id);
        if let Some(store) = &mut list.store {
            // If this fails, the job is there again after a restart, and can be removed then.
            let _ = store.remove_job(id);
        }
        (self.0.on_change)(Change::Removed(id));
    }

    /// Starts the first queued job of every lane where none is running.
    fn start_next(&self, list: &mut List<T>) {
        let mut busy: Vec<&'static str> = list
            .entries
            .iter()
            .filter(|e| e.job.state == State::Running)
            .map(|e| e.job.task.lane())
            .collect();
        for entry in &mut list.entries {
            let lane = entry.job.task.lane();
            if entry.job.state != State::Queued
                || busy.contains(&lane)
                || !entry.job.task.is_possible(&self.0.tools)
            {
                continue;
            }
            busy.push(lane);
            info!(job = entry.job.id, lane, "started");
            entry.job.state = State::Running;
            entry.then = Then::Queue;
            entry.cancel = Cancel::default();
            entry.started = Instant::now();
            entry.pace = Pace::default();
            (self.0.on_change)(Change::Updated(&entry.job));
            let (jobs, job, cancel) = (self.clone(), entry.job.clone(), entry.cancel.clone());
            thread::spawn(move || jobs.run(job, &cancel));
        }
    }

    /// Runs a job on this thread.
    fn run(&self, job: Job<T>, cancel: &Cancel) {
        let id = job.id;
        let mut report = job.report;
        let mut saved = Instant::now();
        let mut on_progress = |report: &T::Report| {
            let mut list = self.lock();
            if let Some(entry) = list.entries.iter_mut().find(|e| e.job.id == id) {
                entry.job.report.clone_from(report);
                let progress = entry.job.progress();
                entry.job.left = progress.and_then(|p| entry.pace.left(p, Instant::now()));
                (self.0.on_change)(Change::Updated(&entry.job));
            }
            if saved.elapsed() >= SAVE_EVERY {
                list.save(id);
                saved = Instant::now();
            }
        };
        let run = || match (self.0.open)() {
            Ok(mut store) => job.task.run(
                &self.0.tools,
                &mut store,
                &mut report,
                cancel,
                &mut on_progress,
            ),
            Err(e) => {
                warn!(job = id, "no library: {e}");
                Finish::Failed(e.to_string())
            }
        };
        match catch_unwind(AssertUnwindSafe(run)) {
            Ok(finish) => self.end(id, Some(report), finish),
            Err(panic) => {
                let reason = format!("a bug in {NAME}: {}", said(&*panic));
                // Its report may be half written. The last progress isn't.
                self.end(id, None, Finish::Failed(reason));
            }
        }
    }

    fn end(&self, id: i64, report: Option<T::Report>, finish: Finish) {
        let mut list = self.lock();
        let Some(entry) = list.entries.iter_mut().find(|e| e.job.id == id) else {
            return;
        };
        if let Some(report) = report {
            entry.job.report = report;
        }
        entry.job.took = Some(entry.job.took.unwrap_or_default() + entry.started.elapsed());
        let state = match (finish, entry.then) {
            (_, Then::Remove) => None,
            (_, Then::Again) | (Finish::Stopped, Then::Queue) => Some(State::Queued),
            (Finish::Done, _) => Some(State::Done),
            (_, Then::Cancel) => Some(State::Cancelled),
            (_, Then::Pause) => Some(State::Paused),
            (Finish::Failed(reason), Then::Queue) => Some(State::Failed(reason)),
        };
        match state {
            Some(state) => self.set(&mut list, id, state),
            None => self.forget(&mut list, id),
        }
        self.start_next(&mut list);
    }

    /// The list with the saved jobs in it.
    fn loaded(&self) -> Result<MutexGuard<'_, List<T>>, StoreError> {
        let _loading = self
            .0
            .loading
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let mut list = self.lock();
        if list.store.is_none() {
            drop(list);
            let store = (self.0.open)()?;
            let saved = store.saved_jobs()?;
            list = self.lock();
            list.store = Some(store);
            // A task that this version can't read was saved by a newer one, which will want it back.
            for job in saved.iter().filter_map(read) {
                (self.0.on_change)(Change::Updated(&job));
                list.entries.push(Entry::new(job));
            }
            self.start_next(&mut list);
        }
        Ok(list)
    }

    fn lock(&self) -> MutexGuard<'_, List<T>> {
        // The list is valid at every point where a panic could happen.
        self.0.list.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl<T: Task> Entry<T> {
    fn new(job: Job<T>) -> Self {
        Self {
            job,
            cancel: Cancel::default(),
            then: Then::Queue,
            started: Instant::now(),
            pace: Pace::default(),
        }
    }
}

impl<T: Task> List<T> {
    /// Saves a job as it should be after a restart, or removes the saved one if nothing is left to do. If that fails,
    /// such as on a full disk, the job goes on all the same. After a restart it then repeats some of its work, which
    /// does no harm.
    fn save(&mut self, id: i64) {
        let entry = self.entries.iter().find(|e| e.job.id == id);
        let (Some(store), Some(entry)) = (&mut self.store, entry) else {
            return;
        };
        let state = match (&entry.job.state, entry.then) {
            (State::Running, Then::Pause) => &State::Paused,
            (State::Running, Then::Queue | Then::Again) => &State::Queued,
            (State::Running, Then::Cancel | Then::Remove) => &State::Cancelled,
            (other, _) => other,
        };
        if state.is_over() {
            noted(id, store.remove_job(id));
            return;
        }
        let (Some(state), Some(report)) = (json(state), json(&entry.job.report)) else {
            return;
        };
        if let Some(false) = noted(id, store.update_job(id, &state, &report))
            && let Some(task) = json(&*entry.job.task)
        {
            // It was cancelled before, and the player changed their mind.
            let job = SavedJob {
                id,
                task,
                state,
                report,
            };
            noted(id, store.restore_job(&job));
        }
    }
}

/// What saving a job gave. That it failed is only a line in the log.
fn noted<T>(id: i64, saved: Result<T, StoreError>) -> Option<T> {
    saved
        .inspect_err(|e| warn!(job = id, "not saved: {e}"))
        .ok()
}

fn read<T: Task>(saved: &SavedJob) -> Option<Job<T>> {
    let task = serde_json::from_str(&saved.task).ok()?;
    let state = serde_json::from_str(&saved.state).ok()?;
    // Without its report, the job starts over.
    let report = serde_json::from_str(&saved.report).unwrap_or_default();
    Some(Job::new(saved.id, task, state, report))
}

fn json(value: &impl Serialize) -> Option<String> {
    serde_json::to_string(value).ok()
}

/// The words of a panic.
fn said(panic: &(dyn Any + Send)) -> &str {
    let text = panic.downcast_ref::<String>().map(String::as_str);
    text.or_else(|| panic.downcast_ref::<&str>().copied())
        .unwrap_or("no reason given")
}

#[cfg(test)]
mod tests;
