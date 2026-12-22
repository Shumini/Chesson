//! The list of jobs, and the threads that run them.

use std::{
    any::Any,
    fmt::{self, Debug, Formatter},
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    thread,
    time::{Duration, Instant},
};

use chesson_import::Cancel;
use chesson_store::{SavedJob, Store, StoreError};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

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

/// How a task ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Finish {
    /// There is nothing left to do.
    Done,
    /// It was cancelled before it was done.
    Stopped,
    /// It can't go on, for this reason.
    Failed(String),
}

/// What a job is doing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    /// Waits for the jobs before it. Running jobs are saved as this, so that they start again after a restart.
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
    fn is_over(&self) -> bool {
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
}

impl<T: Task> Clone for Job<T> {
    fn clone(&self) -> Self {
        Self {
            id: self.id,
            task: Arc::clone(&self.task),
            state: self.state.clone(),
            report: self.report.clone(),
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
    list: Mutex<List<T>>,
}

struct List<T: Task> {
    /// `None` until the saved jobs were loaded.
    store: Option<Store>,
    entries: Vec<Entry<T>>,
}

struct Entry<T: Task> {
    job: Job<T>,
    /// Stops the run that is under way. Each run has its own.
    cancel: Cancel,
    /// What becomes of the job once its run has stopped.
    then: Then,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Then {
    Cancel,
    Pause,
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
            list: Mutex::new(List {
                store: None,
                entries: Vec::new(),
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
                State::Running => {
                    if entry.then != Then::Pause {
                        entry.then = Then::Queue;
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
            store.add_job(&json(&task), &json(&state), &json(&report))
        })?;
        let job = Job {
            id,
            task: Arc::new(task),
            state,
            report,
        };
        (self.0.on_change)(Change::Updated(&job));
        list.entries.push(Entry::new(job));
        self.start_next(&mut list);
        Ok(id)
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
            State::Running => entry.then = Then::Queue,
            State::Paused | State::Failed(_) => self.set(&mut list, id, State::Queued),
            State::Cancelled => {
                // It was no longer saved.
                let job = entry.job.clone();
                let saved = list.store.as_mut().map(|store| {
                    store.add_job(&json(&*job.task), &json(&State::Queued), &json(&job.report))
                });
                let Some(Ok(new)) = saved else { return };
                self.forget(&mut list, id);
                let job = Job {
                    id: new,
                    state: State::Queued,
                    ..job
                };
                (self.0.on_change)(Change::Updated(&job));
                list.entries.push(Entry::new(job));
            }
            State::Queued | State::Done => return,
        }
        self.start_next(&mut list);
    }

    /// Stops a job for good. What it did stays, and so does its place in the list.
    pub fn cancel(&self, id: i64) {
        self.stop(id, Then::Cancel);
    }

    /// Takes a job off the list, and stops it if it is running.
    pub fn remove(&self, id: i64) {
        self.stop(id, Then::Remove);
    }

    /// All jobs, in the order they were added.
    pub fn list(&self) -> Vec<Job<T>> {
        self.lock().entries.iter().map(|e| e.job.clone()).collect()
    }

    /// Tells of every job again, in order with the changes, for a listener that has just come.
    pub fn repeat(&self) {
        for entry in &self.lock().entries {
            (self.0.on_change)(Change::Updated(&entry.job));
        }
    }

    fn stop(&self, id: i64, then: Then) {
        let mut list = self.lock();
        let Some(entry) = list.entries.iter_mut().find(|e| e.job.id == id) else {
            return;
        };
        if entry.job.state == State::Running {
            // Its thread does the rest.
            if entry.then != Then::Remove {
                entry.then = then;
            }
            entry.cancel.cancel();
            return;
        }
        let paused = entry.job.state == State::Paused;
        match then {
            Then::Remove => self.forget(&mut list, id),
            Then::Pause if entry.job.state == State::Queued => {
                self.set(&mut list, id, State::Paused);
            }
            Then::Cancel if paused || !entry.job.state.is_over() => {
                self.set(&mut list, id, State::Cancelled);
            }
            _ => {}
        }
    }

    /// Changes a job's state, and saves it.
    fn set(&self, list: &mut List<T>, id: i64, state: State) {
        let Some(entry) = list.entries.iter_mut().find(|e| e.job.id == id) else {
            return;
        };
        entry.job.state = state;
        if let Some(store) = &mut list.store {
            entry.save(store);
        }
        (self.0.on_change)(Change::Updated(&entry.job));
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
            if entry.job.state != State::Queued || busy.contains(&lane) {
                continue;
            }
            busy.push(lane);
            entry.job.state = State::Running;
            entry.then = Then::Queue;
            entry.cancel = Cancel::default();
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
            let List { store, entries } = &mut *list;
            if let Some(entry) = entries.iter_mut().find(|e| e.job.id == id) {
                entry.job.report.clone_from(report);
                if saved.elapsed() >= SAVE_EVERY
                    && let Some(store) = store
                {
                    entry.save(store);
                    saved = Instant::now();
                }
                (self.0.on_change)(Change::Updated(&entry.job));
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
            Err(e) => Finish::Failed(e.to_string()),
        };
        let finish = catch_unwind(AssertUnwindSafe(run))
            .unwrap_or_else(|panic| Finish::Failed(format!("a bug in Chesson: {}", said(&*panic))));
        self.end(id, report, finish);
    }

    fn end(&self, id: i64, report: T::Report, finish: Finish) {
        let mut list = self.lock();
        let Some(entry) = list.entries.iter_mut().find(|e| e.job.id == id) else {
            return;
        };
        entry.job.report = report;
        let state = match (finish, entry.then) {
            (_, Then::Remove) => None,
            (Finish::Done, _) => Some(State::Done),
            (_, Then::Cancel) => Some(State::Cancelled),
            (_, Then::Pause) => Some(State::Paused),
            (Finish::Failed(reason), Then::Queue) => Some(State::Failed(reason)),
            (Finish::Stopped, Then::Queue) => Some(State::Queued),
        };
        match state {
            Some(state) => self.set(&mut list, id, state),
            None => self.forget(&mut list, id),
        }
        self.start_next(&mut list);
    }

    /// The list with the saved jobs in it.
    fn loaded(&self) -> Result<MutexGuard<'_, List<T>>, StoreError> {
        let mut list = self.lock();
        if list.store.is_none() {
            let store = (self.0.open)()?;
            let saved = store.saved_jobs()?;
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
        }
    }

    /// Saves the job, or removes the saved one once it is over. If that fails, such as on a full disk, the job goes on
    /// all the same. After a restart it then repeats some of its work, which does no harm.
    fn save(&self, store: &mut Store) {
        let Job {
            id, state, report, ..
        } = &self.job;
        let _ = if state.is_over() {
            store.remove_job(*id)
        } else {
            let state = match state {
                State::Running if self.then == Then::Pause => &State::Paused,
                State::Running => &State::Queued,
                other => other,
            };
            store.update_job(*id, &json(state), &json(report))
        };
    }
}

fn read<T: Task>(saved: &SavedJob) -> Option<Job<T>> {
    Some(Job {
        id: saved.id,
        task: Arc::new(serde_json::from_str(&saved.task).ok()?),
        state: serde_json::from_str(&saved.state).ok()?,
        // Without it, the job starts over.
        report: serde_json::from_str(&saved.report).unwrap_or_default(),
    })
}

fn json(value: &impl Serialize) -> String {
    // Tasks, states and reports are plain data, which can always be written as JSON.
    serde_json::to_string(value).unwrap_or_default()
}

/// The words of a panic.
fn said(panic: &(dyn Any + Send)) -> &str {
    let text = panic.downcast_ref::<String>().map(String::as_str);
    text.or_else(|| panic.downcast_ref::<&str>().copied())
        .unwrap_or("no reason given")
}

#[cfg(test)]
mod tests;
