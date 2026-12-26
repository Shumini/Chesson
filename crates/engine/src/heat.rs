//! Whether the system says that the computer is too hot, so that the engines do less (NFR-SAFE-01, ADR 0032).

use std::{
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        mpsc::{SyncSender, sync_channel},
    },
    thread,
    time::{Duration, Instant},
};

use tracing::{info, warn};

/// How long an answer of the system counts.
const LOOK_EVERY: Duration = Duration::from_secs(10);
/// How long the engines do less after the last sign of heat. Otherwise they would heat it up again at once.
const COOL_DOWN: Duration = Duration::from_mins(1);

/// Whether the computer is too hot. Clones share what they know, and ask the system only while somebody asks them.
#[derive(Debug, Clone)]
pub struct Heat {
    known: Arc<Mutex<Known>>,
    /// Has the thread look. It ends once this is gone.
    look: SyncSender<()>,
}

#[derive(Debug, Default)]
struct Known {
    looked_at: Option<Instant>,
    high_until: Option<Instant>,
}

impl Heat {
    /// What the system says about this computer.
    ///
    /// # Errors
    /// Fails if the system has no thread left.
    pub fn of_this_computer() -> std::io::Result<Self> {
        let mut sensor = system::Sensor::new();
        let mut has_failed = false;
        Self::told_by(move || {
            sensor.is_high().unwrap_or_else(|error| {
                if !has_failed {
                    warn!("the system doesn't say whether the computer is hot: {error}");
                }
                has_failed = true;
                false
            })
        })
    }

    /// What `is_high` says, which may take a while to answer. It is asked on a thread of its own.
    ///
    /// # Errors
    /// Fails if the system has no thread left.
    pub fn told_by(mut is_high: impl FnMut() -> bool + Send + 'static) -> std::io::Result<Self> {
        let known = Arc::new(Mutex::new(Known::default()));
        // One look at a time is enough.
        let (look, looks) = sync_channel(1);
        let told = Arc::clone(&known);
        thread::Builder::new()
            .name("heat".to_owned())
            .spawn(move || {
                for () in looks {
                    if is_high() {
                        let mut known = lock(&told);
                        if known.high_until.is_none() {
                            info!("the computer is hot, so the engines do less");
                        }
                        known.high_until = Some(Instant::now() + COOL_DOWN);
                    }
                }
            })?;
        Ok(Self { known, look })
    }

    /// Whether the engines should do less. Answers at once with what is known, and has the system asked again if that is
    /// old.
    pub fn is_high(&self) -> bool {
        let now = Instant::now();
        let mut known = lock(&self.known);
        if known
            .looked_at
            .is_none_or(|at| now.duration_since(at) >= LOOK_EVERY)
        {
            known.looked_at = Some(now);
            // If it is full, somebody has just asked.
            let _ = self.look.try_send(());
        }
        known.high_until = known.high_until.filter(|&until| now < until);
        known.high_until.is_some()
    }
}

fn lock(known: &Mutex<Known>) -> MutexGuard<'_, Known> {
    known.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Linux slows the processor down by itself when it gets too hot, and says so in two places: a "cooling device" that is
/// on, and on Intel's processors counters of how often that happened. AMD's do it without telling the system.
#[cfg(target_os = "linux")]
mod system {
    use std::{
        fs, io,
        path::{Path, PathBuf},
    };

    #[derive(Debug)]
    pub(super) struct Sensor {
        /// `/sys`, or a copy in a test.
        sys: PathBuf,
        /// How often the processor was slowed down until the last look.
        slowed_down: Option<u64>,
    }

    impl Sensor {
        pub(super) fn new() -> Self {
            Self::at(Path::new("/sys"))
        }

        pub(super) fn at(sys: &Path) -> Self {
            Self {
                sys: sys.to_owned(),
                slowed_down: None,
            }
        }

        #[expect(clippy::unnecessary_wraps, reason = "other systems can fail")]
        pub(super) fn is_high(&mut self) -> io::Result<bool> {
            let slowed_down = self.slowed_down();
            let is_more = self.slowed_down.is_some_and(|before| slowed_down > before);
            self.slowed_down = Some(slowed_down);
            Ok(is_more || self.is_cooling())
        }

        /// Whether the system holds the processor back to cool it.
        fn is_cooling(&self) -> bool {
            folders(&self.sys.join("class/thermal"), "cooling_device").any(|device| {
                let is_processor = read(&device.join("type")).is_some_and(|kind| {
                    kind == "Processor"
                        || kind.starts_with("cpufreq-")
                        || kind.starts_with("thermal-cpufreq")
                });
                is_processor && number(&device.join("cur_state")).is_some_and(|state| state > 0)
            })
        }

        fn slowed_down(&self) -> u64 {
            folders(&self.sys.join("devices/system/cpu"), "cpu")
                .flat_map(|cpu| {
                    ["core_throttle_count", "package_throttle_count"]
                        .map(|counter| cpu.join("thermal_throttle").join(counter))
                })
                .filter_map(|counter| number(&counter))
                .sum()
        }
    }

    /// The folders in `parent` whose names begin with `name`. None if there is no such place on this computer.
    fn folders(parent: &Path, name: &'static str) -> impl Iterator<Item = PathBuf> {
        let entries = fs::read_dir(parent).into_iter().flatten().flatten();
        entries
            .filter(move |entry| entry.file_name().to_string_lossy().starts_with(name))
            .map(|entry| entry.path())
    }

    fn read(file: &Path) -> Option<String> {
        Some(fs::read_to_string(file).ok()?.trim().to_owned())
    }

    fn number(file: &Path) -> Option<u64> {
        read(file)?.parse().ok()
    }
}

/// macOS has four levels, and asks programs to do less from the third one on.
#[cfg(target_os = "macos")]
mod system {
    use std::io;

    use objc2_foundation::{NSProcessInfo, NSProcessInfoThermalState};

    #[derive(Debug)]
    pub(super) struct Sensor;

    impl Sensor {
        pub(super) fn new() -> Self {
            Self
        }

        #[expect(
            clippy::unnecessary_wraps,
            clippy::unused_self,
            reason = "as on other systems"
        )]
        pub(super) fn is_high(&mut self) -> io::Result<bool> {
            let state = NSProcessInfo::processInfo().thermalState();
            Ok(state == NSProcessInfoThermalState::Serious
                || state == NSProcessInfoThermalState::Critical)
        }
    }
}

/// Windows counts, for each thermal zone, how much of its speed the processor may still use, and why it isn't all.
#[cfg(target_os = "windows")]
mod system {
    use serde::Deserialize;
    use wmi::{WMIConnection, WMIResult};

    const ZONES: &str = "SELECT PercentPassiveLimit, ThrottleReasons \
        FROM Win32_PerfRawData_Counters_ThermalZoneInformation";
    /// The bit of `ThrottleReasons` that stands for heat. The other one stands for the power supply.
    const HEAT: u32 = 1;

    #[derive(Debug)]
    pub(super) struct Sensor;

    #[derive(Debug, Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Zone {
        percent_passive_limit: u32,
        throttle_reasons: u32,
    }

    impl Sensor {
        pub(super) fn new() -> Self {
            Self
        }

        #[expect(clippy::unused_self, reason = "as on other systems")]
        pub(super) fn is_high(&mut self) -> WMIResult<bool> {
            let zones: Vec<Zone> = WMIConnection::new()?.raw_query(ZONES)?;
            Ok(zones
                .iter()
                .any(|zone| zone.throttle_reasons & HEAT != 0 && zone.percent_passive_limit < 100))
        }
    }
}

/// Phones don't tell yet (Phase 4).
#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
mod system {
    use std::io;

    #[derive(Debug)]
    pub(super) struct Sensor;

    impl Sensor {
        pub(super) fn new() -> Self {
            Self
        }

        #[expect(
            clippy::unnecessary_wraps,
            clippy::unused_self,
            reason = "as on other systems"
        )]
        pub(super) fn is_high(&mut self) -> io::Result<bool> {
            Ok(false)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Verifies: NFR-SAFE-01
    #[test]
    fn the_system_can_be_asked() {
        let mut sensor = system::Sensor::new();
        sensor.is_high().unwrap();
        // A second time too.
        sensor.is_high().unwrap();
    }

    // Verifies: NFR-SAFE-01
    #[test]
    fn heat_counts_for_a_while_after_its_last_sign() {
        let heat = Heat::told_by(|| true).unwrap();
        // Nothing is known yet, and nobody waits for it.
        assert!(!heat.is_high());
        while !heat.is_high() {
            thread::sleep(Duration::from_millis(1));
        }
        lock(&heat.known).high_until = Some(Instant::now());
        assert!(!heat.is_high());

        let cool = Heat::told_by(|| false).unwrap();
        for _ in 0..20 {
            assert!(!cool.is_high());
            thread::sleep(Duration::from_millis(1));
        }
    }

    // Verifies: NFR-SAFE-01
    #[test]
    fn the_system_is_asked_only_now_and_then() {
        let (asked, answers) = std::sync::mpsc::channel();
        let heat = Heat::told_by(move || asked.send(()).is_err()).unwrap();
        for _ in 0..100 {
            heat.is_high();
        }
        drop(heat);
        // The thread has ended, because nobody can ask any more.
        assert_eq!(answers.iter().count(), 1);
    }

    // Verifies: NFR-SAFE-01
    #[cfg(target_os = "linux")]
    #[test]
    fn linux_says_when_it_slows_the_processor_down() {
        let sys = tempfile::tempdir().unwrap();
        let write = |file: &str, text: &str| {
            let file = sys.path().join(file);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        };
        let mut sensor = system::Sensor::at(sys.path());
        assert!(!sensor.is_high().unwrap(), "it says nothing");

        // A fan that turns doesn't matter.
        write("class/thermal/cooling_device0/type", "Fan\n");
        write("class/thermal/cooling_device0/cur_state", "3\n");
        write("class/thermal/cooling_device1/type", "Processor\n");
        write("class/thermal/cooling_device1/cur_state", "0\n");
        assert!(!sensor.is_high().unwrap());
        write("class/thermal/cooling_device1/cur_state", "2\n");
        assert!(sensor.is_high().unwrap());
        write("class/thermal/cooling_device1/cur_state", "0\n");

        let counter = "devices/system/cpu/cpu1/thermal_throttle/package_throttle_count";
        write(counter, "7\n");
        let mut sensor = system::Sensor::at(sys.path());
        assert!(!sensor.is_high().unwrap(), "it was hot before");
        assert!(!sensor.is_high().unwrap());
        write(counter, "9\n");
        assert!(sensor.is_high().unwrap());
        assert!(!sensor.is_high().unwrap());
    }
}
