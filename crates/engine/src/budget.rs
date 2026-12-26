//! How much of the computer an engine may use (A-12, NFR-SAFE-01).

use crate::Settings;

/// The sizes of the hash table to choose from, in MB. Stockfish takes any size.
const HASH_SIZES_MB: [u32; 16] = [
    16, 32, 64, 128, 256, 512, 768, 1024, 1536, 2048, 3072, 4096, 6144, 8192, 12288, 16384,
];
/// The most that is used without being asked for. In the 30 seconds that a position gets, 3 threads fill about 60% of it,
/// and four times as much gets no deeper (ADR 0029).
const MAX_AUTOMATIC_HASH_MB: u32 = 512;
/// The memory of the first engine of a pool, with the network that all of them share, and of each further one. Measured
/// with Stockfish 19 and a hash table of 16 MB. Half of the engines can get one of 64 MB, for deep reviews (ADR 0031).
const FIRST_ENGINE_MB: u32 = 270 + DEEP_HASH_MB;
const NEXT_ENGINE_MB: u32 = 60 + DEEP_HASH_MB / 2;
const DEEP_HASH_MB: u32 = 64 - 16;
/// More engines than this hardly shorten the review of one game, which has some 80 positions.
const MOST_ENGINES: u32 = 8;

/// What a computer has to give.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Machine {
    /// Logical processor cores, as many as threads can run at once.
    pub cores: u32,
    /// The cores that the processor really has. Two threads on one of them get in each other's way.
    pub physical_cores: u32,
    /// Memory in MB.
    pub memory_mb: u32,
}

impl Machine {
    /// This computer.
    pub fn this() -> Self {
        // A system that doesn't tell gets the smallest hash table.
        let memory = sysinfo::System::new().map_or(0, |mut system| {
            system.refresh_memory_specifics(sysinfo::MemoryRefreshKind::nothing().with_ram());
            system.total_memory()
        });
        let cores = std::thread::available_parallelism()
            .map_or(1, |cores| u32::try_from(cores.get()).unwrap_or(u32::MAX));
        Self {
            cores,
            // Of a system that doesn't tell only the logical ones are known.
            physical_cores: sysinfo::System::physical_core_count()
                .ok()
                .and_then(|physical| u32::try_from(physical).ok())
                .map_or(cores, |physical| physical.clamp(1, cores)),
            memory_mb: u32::try_from(memory / (1024 * 1024)).unwrap_or(u32::MAX),
        }
    }

    /// The sizes of the hash table that this computer can afford: up to a quarter of its memory.
    pub fn hash_sizes(self) -> Vec<u32> {
        let mut sizes = HASH_SIZES_MB.to_vec();
        sizes.retain(|&size| size <= self.memory_mb / 4);
        if sizes.is_empty() {
            sizes.push(HASH_SIZES_MB[0]);
        }
        sizes
    }

    /// What is used unless the player chooses something else: half of the physical cores, and a thirty-second of the
    /// memory. More threads than that make the engine a little stronger, but the computer hot, loud and slow.
    pub fn automatic(self) -> Settings {
        // A computer sold with 16 GB reports a little less.
        let installed_mb = self.memory_mb.div_ceil(1024).saturating_mul(1024);
        let share = (installed_mb / 32).min(MAX_AUTOMATIC_HASH_MB);
        let sizes = self.hash_sizes();
        Settings {
            threads: (self.physical_cores / 2).max(1),
            hash_mb: sizes
                .iter()
                .rfind(|&&size| size <= share)
                .map_or(sizes[0], |&size| size),
        }
    }

    /// How many engines with one thread may run side by side in a [`Pool`](crate::Pool): one physical core stays
    /// free, and they take at most a quarter of the memory. On the smallest computers that is still one.
    pub fn engines(self) -> u32 {
        let for_more = (self.memory_mb / 4).saturating_sub(FIRST_ENGINE_MB);
        (self.physical_cores.saturating_sub(1))
            .min(1 + for_more / NEXT_ENGINE_MB)
            .clamp(1, MOST_ENGINES)
    }

    /// The settings for what the player chose, as far as this computer can afford it. `None` leaves the choice to
    /// [`Self::automatic`].
    pub fn settings(self, threads: Option<u32>, hash_mb: Option<u32>) -> Settings {
        let automatic = self.automatic();
        let most = self.hash_sizes().last().copied();
        Settings {
            threads: threads.map_or(automatic.threads, |threads| threads.clamp(1, self.cores)),
            hash_mb: hash_mb.map_or(automatic.hash_mb, |size| {
                size.clamp(HASH_SIZES_MB[0], most.unwrap_or(size))
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Verifies: NFR-SAFE-01
    #[test]
    fn half_of_the_cores_and_a_little_of_the_memory_are_used() {
        for (cores, physical_cores, memory_mb, threads, hash_mb) in [
            (8, 8, 7_900, 4, 256),
            (16, 8, 16_300, 4, 512),
            (32, 16, 65_000, 8, 512),
            (4, 4, 5_800, 2, 128),
            (4, 2, 3_900, 1, 128),
            (2, 1, 1_000, 1, 32),
            (1, 1, 40, 1, 16),
        ] {
            let machine = Machine {
                cores,
                physical_cores,
                memory_mb,
            };
            assert_eq!(
                machine.automatic(),
                Settings { threads, hash_mb },
                "{machine:?}"
            );
        }
    }

    // Verifies: NFR-SAFE-01
    #[test]
    fn nobody_can_ask_for_more_than_a_quarter_of_the_memory() {
        let machine = Machine {
            cores: 8,
            physical_cores: 4,
            memory_mb: 16_300,
        };
        assert_eq!(machine.hash_sizes().last(), Some(&3072));
        let most = machine.settings(Some(99), Some(16_384));
        assert_eq!((most.threads, most.hash_mb), (8, 3072));
        let least = machine.settings(Some(0), Some(0));
        assert_eq!((least.threads, least.hash_mb), (1, 16));
        assert_eq!(machine.settings(None, None), machine.automatic());
    }

    // Verifies: NFR-SAFE-01
    #[test]
    fn a_pool_leaves_a_core_and_three_quarters_of_the_memory() {
        for (cores, physical_cores, memory_mb, engines) in [
            (8, 8, 7_900, 7),
            (16, 8, 16_300, 7),
            (4, 4, 7_900, 3),
            (32, 16, 65_000, 8),
            (8, 8, 2_000, 3),
            (8, 8, 1_000, 1),
            (1, 1, 7_900, 1),
        ] {
            let machine = Machine {
                cores,
                physical_cores,
                memory_mb,
            };
            assert_eq!(machine.engines(), engines, "{machine:?}");
        }
    }

    #[test]
    fn this_computer_is_known() {
        let machine = Machine::this();
        assert!(
            machine.physical_cores >= 1
                && machine.physical_cores <= machine.cores
                && machine.memory_mb >= 256,
            "{machine:?}"
        );
    }
}
