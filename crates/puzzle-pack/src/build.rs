use std::{
    fs::{self, File},
    io::{self, BufReader, BufWriter, Write},
    path::{Path, PathBuf},
};

use serde::Serialize;
use thiserror::Error;

use crate::{
    choose::{choose, sort_by_rating},
    counts::Counts,
    database::Database,
    hashed::Hashed,
    pack,
    report::Report,
};

/// zstd's highest level that needs no more memory than usual to unpack.
const COMPRESSION: i32 = 19;

/// How many threads compress. A fixed number, so that every computer makes the same file.
const COMPRESSION_THREADS: u32 = 4;

/// If more than one line in this many can't be used, the database is not what this builder knows.
const LINES_PER_REFUSAL: u64 = 1000;

/// Why a pack was not built.
#[derive(Debug, Error)]
pub enum BuildError {
    /// The version is not a date.
    #[error("{0} is not a date like 2026-12-01")]
    Version(String),
    /// The database could not be read or unpacked.
    #[error("the puzzle database could not be read: {0}")]
    Read(io::Error),
    /// The file is not the Lichess puzzle database, or Lichess took a column away.
    #[error("the database has no column {missing}. Its first line is: {header}")]
    Header {
        /// The first column that was not found.
        missing: &'static str,
        /// The first line of the file.
        header: String,
    },
    /// Too much of the database makes no sense.
    #[error("too many lines can't be used:\n{0}")]
    Refused(String),
    /// There is nothing to build a pack from.
    #[error("the puzzle database is empty")]
    Empty,
    /// The pack could not be made.
    #[error("the pack could not be made: {0}")]
    Pack(#[from] rusqlite::Error),
    /// A file could not be written.
    #[error("{path} could not be written: {error}")]
    Write {
        /// The file.
        path: PathBuf,
        /// What went wrong.
        error: io::Error,
    },
}

/// Which pack to build.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Size {
    /// About this many puzzles, with every theme in every rating band. The app's starter pack has
    /// [`Size::STARTER`].
    Starter(usize),
    /// Every puzzle of the database.
    Full,
}

impl Size {
    /// The starter pack that FR-TAC-09 asks for.
    pub const STARTER: Self = Self::Starter(300_000);

    /// The pack's name, which stays the same in every version.
    pub fn pack_name(self) -> &'static str {
        match self {
            Self::Starter(_) => "puzzles-starter",
            Self::Full => "puzzles-full",
        }
    }
}

/// What the app has to know about a pack before it downloads it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    /// The pack's name: `puzzles-starter` or `puzzles-full`.
    pub pack: &'static str,
    /// The date of the database it was made from.
    pub version: String,
    /// The version of its tables ([`FORMAT`](crate::FORMAT)).
    pub format: i32,
    /// How many puzzles it has.
    pub puzzles: usize,
    /// The name of the file to download: an SQLite file, compressed with Zstandard.
    pub file: String,
    /// The size of that file in bytes.
    pub size: u64,
    /// The SHA-256 of that file.
    pub sha256: String,
    /// The size in bytes once unpacked.
    pub unpacked_size: u64,
    /// Where the puzzles come from.
    pub source: Source,
}

/// The database a pack was made from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    /// Where Lichess publishes it.
    pub url: &'static str,
    /// The SHA-256 of the file that was read.
    pub sha256: String,
    /// The licence of the puzzles.
    pub licence: &'static str,
}

impl Source {
    pub(crate) const URL: &str = "https://database.lichess.org/lichess_db_puzzle.csv.zst";
    pub(crate) const LICENCE: &str = "CC0-1.0";
}

/// A finished pack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Built {
    /// The pack.
    pub pack: PathBuf,
    /// The manifest, a JSON file.
    pub manifest: PathBuf,
    /// The report, a Markdown file.
    pub report: PathBuf,
}

/// Builds a pack from `database`, the file `lichess_db_puzzle.csv.zst`, into the folder `out`.
///
/// `version` is the date of the database, such as `2026-12-01`. The same database always gives the same pack.
/// Reading the whole database takes about 3 GB of memory.
///
/// # Errors
/// Returns an error if the database can't be read or is not what it should be, or if a file can't be written.
pub fn build(database: &Path, version: &str, size: Size, out: &Path) -> Result<Built, BuildError> {
    if !is_date(version) {
        return Err(BuildError::Version(version.to_owned()));
    }
    let (database, sha256) = read(database)?;
    let chosen = match size {
        Size::Starter(puzzles) => choose(&database, puzzles),
        Size::Full => {
            let mut all: Vec<usize> = (0..database.puzzles.len()).collect();
            sort_by_rating(&mut all, &database.puzzles);
            all
        }
    };

    let name = format!("{}-{version}", size.pack_name());
    let failed = |path: &Path| {
        let path = path.to_owned();
        move |error| BuildError::Write { path, error }
    };
    fs::create_dir_all(out).map_err(failed(out))?;
    let scratch = tempfile::tempdir_in(out).map_err(failed(out))?;
    let unpacked = scratch.path().join("pack.sqlite");
    pack::write(&unpacked, size, version, &database, &chosen)?;

    let file = format!("{name}.sqlite.zst");
    let built = Built {
        pack: out.join(&file),
        manifest: out.join(format!("{name}.json")),
        report: out.join(format!("{name}.md")),
    };
    let (packed_size, packed_sha256) =
        compress(&unpacked, &built.pack).map_err(failed(&built.pack))?;
    let manifest = Manifest {
        pack: size.pack_name(),
        version: version.to_owned(),
        format: pack::FORMAT,
        puzzles: chosen.len(),
        file,
        size: packed_size,
        sha256: packed_sha256,
        unpacked_size: fs::metadata(&unpacked).map_err(failed(&unpacked))?.len(),
        source: Source {
            url: Source::URL,
            sha256,
            licence: Source::LICENCE,
        },
    };
    let report = Report {
        manifest: &manifest,
        database: &database,
        available: Counts::of(database.themes.len(), &database.puzzles),
        packed: Counts::of(
            database.themes.len(),
            chosen.iter().map(|&place| &database.puzzles[place]),
        ),
    };
    // The manifest comes last: a pack without one is not finished.
    fs::write(&built.report, report.to_string()).map_err(failed(&built.report))?;
    let mut json = serde_json::to_string_pretty(&manifest)
        .map_err(|error| failed(&built.manifest)(error.into()))?;
    json.push('\n');
    fs::write(&built.manifest, json).map_err(failed(&built.manifest))?;
    Ok(built)
}

/// The database, and the SHA-256 of its file.
fn read(path: &Path) -> Result<(Database, String), BuildError> {
    let mut file = Hashed::new(File::open(path).map_err(BuildError::Read)?);
    let database = {
        let unpacked = zstd::Decoder::new(&mut file).map_err(BuildError::Read)?;
        Database::read(BufReader::new(unpacked))?
    };
    let refused: u64 = database.refused.values().sum();
    if refused * LINES_PER_REFUSAL > database.puzzles.len() as u64 + refused {
        return Err(BuildError::Refused(crate::report::refusals(&database)));
    }
    if database.puzzles.is_empty() {
        return Err(BuildError::Empty);
    }
    Ok((database, file.finish().1))
}

/// Compresses a file, and returns the size and the SHA-256 of the result.
fn compress(from: &Path, to: &Path) -> io::Result<(u64, String)> {
    let mut encoder =
        zstd::Encoder::new(Hashed::new(BufWriter::new(File::create(to)?)), COMPRESSION)?;
    encoder.multithread(COMPRESSION_THREADS)?;
    encoder.include_checksum(true)?;
    // The unpacked size goes into the file, so that whoever unpacks it can check for space.
    encoder.set_pledged_src_size(Some(fs::metadata(from)?.len()))?;
    io::copy(&mut File::open(from)?, &mut encoder)?;
    let mut file = encoder.finish()?;
    file.flush()?;
    Ok(file.finish())
}

/// Whether the text is a date like `2026-12-01`. It becomes part of file names.
fn is_date(text: &str) -> bool {
    let parts: Vec<&str> = text.split('-').collect();
    let number = |text: &str, digits: usize| {
        (text.len() == digits && text.bytes().all(|b| b.is_ascii_digit()))
            .then(|| text.parse::<u32>().ok())
            .flatten()
    };
    let [year, month, day] = parts[..] else {
        return false;
    };
    number(year, 4).is_some()
        && number(month, 2).is_some_and(|month| (1..=12).contains(&month))
        && number(day, 2).is_some_and(|day| (1..=31).contains(&day))
}
