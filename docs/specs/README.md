# Slice specs

Each feature slice gets one spec here before code starts (section 3.3 of the
[requirements](../requirements/requirements.md), step 1, and NFR-MNT-04). A spec is one page. It names the
requirement IDs the slice covers in its front matter, and `pnpm req:check` fails if that list is missing or cites
an ID that does not exist.

Start from [_template.md](_template.md) and name the file after the slice, for example `lichess-import.md`.

`docs/spec/` (singular) is a different folder. It holds the versioned specifications that several slices share,
such as the scoring model in `docs/spec/scoring.md`.
