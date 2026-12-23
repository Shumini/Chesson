use crate::database::Puzzle;

/// The width of a rating band, in points.
pub(crate) const BAND: u16 = 100;
/// The lowest band in which every theme needs puzzles starts here (FR-TAC-09).
pub(crate) const LOWEST: u16 = 600;
/// The highest one ends here.
pub(crate) const HIGHEST: u16 = 2800;
/// How many puzzles a theme needs in each band.
pub(crate) const NEEDED: u32 = 200;
/// The number of bands from [`LOWEST`] to [`HIGHEST`].
pub(crate) const BANDS: usize = ((HIGHEST - LOWEST) / BAND) as usize;

/// How many puzzles each theme has in each rating band.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Counts(Vec<[u32; BANDS]>);

impl Counts {
    pub(crate) fn none(themes: usize) -> Self {
        Self(vec![[0; BANDS]; themes])
    }

    pub(crate) fn of<'a>(themes: usize, puzzles: impl IntoIterator<Item = &'a Puzzle>) -> Self {
        let mut counts = Self::none(themes);
        for puzzle in puzzles {
            counts.add(puzzle);
        }
        counts
    }

    pub(crate) fn add(&mut self, puzzle: &Puzzle) {
        if let Some(band) = band_of(puzzle.rating) {
            for &theme in &puzzle.themes {
                self.0[usize::from(theme)][band] += 1;
            }
        }
    }

    /// The puzzles of a theme, band by band.
    pub(crate) fn theme(&self, theme: usize) -> &[u32; BANDS] {
        &self.0[theme]
    }
}

/// The band of a rating, if it is one that every theme has to cover.
pub(crate) fn band_of(rating: u16) -> Option<usize> {
    (LOWEST..HIGHEST)
        .contains(&rating)
        .then(|| usize::from((rating - LOWEST) / BAND))
}

/// The rating at which a band starts.
pub(crate) fn band_start(band: usize) -> usize {
    usize::from(LOWEST) + band * usize::from(BAND)
}
