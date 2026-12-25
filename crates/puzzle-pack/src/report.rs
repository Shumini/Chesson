use std::fmt::{self, Display, Formatter, Write as _};

use crate::{
    build::Manifest,
    counts::{BANDS, Counts, HIGHEST, LOWEST, NEEDED, band_start},
    database::Database,
};

/// What a maintainer has to know about a pack, as Markdown.
pub(crate) struct Report<'a> {
    pub(crate) manifest: &'a Manifest,
    pub(crate) database: &'a Database,
    /// What the database has.
    pub(crate) available: Counts,
    /// What the pack has.
    pub(crate) packed: Counts,
}

impl Display for Report<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let manifest = self.manifest;
        writeln!(f, "# {} {}\n", manifest.offer.pack, manifest.offer.version)?;
        writeln!(
            f,
            "- Puzzles in the database: {}",
            self.database.puzzles.len()
        )?;
        writeln!(f, "- Puzzles in the pack: {}", manifest.offer.puzzles)?;
        writeln!(
            f,
            "- Download: {} bytes, {} bytes unpacked",
            manifest.offer.size, manifest.offer.unpacked_size
        )?;
        writeln!(f, "- SHA-256: `{}`", manifest.offer.sha256)?;
        writeln!(
            f,
            "\n## Lines that were not used\n\n{}",
            refusals(self.database)
        )?;

        let mut themes: Vec<usize> = (0..self.database.themes.len()).collect();
        themes.sort_by_key(|&theme| &self.database.themes[theme]);
        let short: Vec<(usize, u32)> = themes
            .iter()
            .flat_map(|&theme| self.available.theme(theme))
            .copied()
            .enumerate()
            .filter(|&(_, puzzles)| puzzles < NEEDED)
            .collect();
        let cells = themes.len() * BANDS;
        writeln!(f, "## Themes in rating bands\n")?;
        writeln!(
            f,
            "FR-TAC-09 asks for {NEEDED} puzzles of every theme in every band of 100 points from {LOWEST} to {HIGHEST}: \
             {} themes in {BANDS} bands, {cells} cells. The database has fewer in {} of them, and none in {}. \
             The pack has all there are in those.",
            themes.len(),
            short.len(),
            short.iter().filter(|&&(_, puzzles)| puzzles == 0).count(),
        )?;
        for (title, counts) in [
            ("In the database", &self.available),
            ("In the pack", &self.packed),
        ] {
            writeln!(f, "\n### {title}\n")?;
            writeln!(f, "Bold: fewer than {NEEDED}.\n")?;
            self.table(f, &themes, counts)?;
        }
        Ok(())
    }
}

impl Report<'_> {
    fn table(&self, f: &mut Formatter<'_>, themes: &[usize], counts: &Counts) -> fmt::Result {
        write!(f, "| Theme |")?;
        for band in 0..BANDS {
            write!(f, " {} |", band_start(band))?;
        }
        writeln!(f, "\n| --- |{}", " ---: |".repeat(BANDS))?;
        for &theme in themes {
            write!(f, "| {} |", self.database.themes[theme])?;
            for &puzzles in counts.theme(theme) {
                if puzzles < NEEDED {
                    write!(f, " **{puzzles}** |")?;
                } else {
                    write!(f, " {puzzles} |")?;
                }
            }
            writeln!(f)?;
        }
        Ok(())
    }
}

/// How many lines of the database were not used and why, as a Markdown list.
pub(crate) fn refusals(database: &Database) -> String {
    if database.refused.is_empty() {
        return "None.\n".to_owned();
    }
    let mut list = String::new();
    for (refusal, lines) in &database.refused {
        // Writing to a string can't fail.
        let _ = writeln!(list, "- {lines}: {}", refusal.reason());
    }
    list
}
