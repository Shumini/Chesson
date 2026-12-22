# Requirements change log

Every change to [requirements.md](requirements.md) gets an entry here, newest first, in the same pull request.
Section 3.6 of the requirements sets the rules:

- **New version.** A change to a Must requirement, a new feature or a cut needs the project owner's approval.
  It starts a new version heading and links the pull request where the owner approved it.
- **Same version.** Wording fixes, new acceptance criteria and changes to Should or Could requirements are listed
  under the current version.
- **IDs.** An ID is never reused or renumbered. A dropped requirement keeps its row, its statement starts with
  "Withdrawn:" and says why, and the entry here names it.

## 1.1 (2026-12-22)

The project owner approved the layout rules of the art direction, with the nine requirement changes they propose,
on 22 December 2026 ("Art direction approved", in the project chat). Pull request: [#65](https://github.com/Shumini/Chesson/pull/65).

- Must changes:
  - FR-APP-01: navigation is a bottom bar under 600 px wide, otherwise a rail, and a labelled sidebar only when
    it costs the board nothing.
  - FR-APP-09: Settings add Text size (100 to 200%), and Density appears on computers only.
  - FR-ACC-06 and NFR-A11Y-05: rail and bottom bar labels stop growing at 1.3 times and show large on a long press.
  - NFR-USE-05: navigation labels, board coordinates and the wordmark do not count toward the three type sizes.
  - NFR-USE-06: phones may also be turned sideways, and there is no separate tablet layout.
  - NFR-A11Y-06: targets are 48 × 48 px on touch screens, 8 px apart, and 28 × 28 px with a mouse or trackpad.
- Constraint and flow changes:
  - C-9: four weights; the board is the largest square that fits beside a panel of 320 to 560 px, instead of about
    60% of the width.
  - UF-03 step 1 follows C-9.
- Q-21 is decided: no separate tablet layout.
- Art decisions: later the same day the owner accepted the recommended answer to every open art decision
  ("We will go with all your recommended approaches", in the project chat). FR-UI-01 to 10 already followed them,
  so no requirement changes; the note under the open questions now records the answers, and only the final name
  stays open, to be decided before the Phase 1 beta.

## 1.0 (2026-12-18)

- 2026-12-20, art direction applied (Should and Could changes, same version): FR-UI-01 lists the six boards of the
  final art direction, Tournament by default, and measures squares and coordinates by WCAG contrast instead of OKLCH
  lightness; its verification moves from I to T. FR-UI-05 makes Chesson Regular the default set in three palettes,
  with a cast shadow tinted per square; its acceptance adds the palette and shadow checks. FR-UI-10 makes Diagram the
  export and print theme only. Section 8.1 records which art decisions are still open.
- Baseline imported from revision 41 of the
  [reviewed document](https://claude.ai/artifact/YbY3Aw9YFiopPTNtu2DGfQ), approved by the project owner:
  172 functional and 82 non-functional requirements and 16 user flows.
- Section 1 version line changed from "1.0 draft" to "1.0, approved".
- Four diagrams (improvement loop, delivery method, information architecture, first run and import) are not
  copied. Each is replaced by its caption and a link to the reviewed document.
