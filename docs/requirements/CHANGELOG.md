# Requirements change log

Every change to [requirements.md](requirements.md) gets an entry here, newest first, in the same pull request.
Section 3.6 of the requirements sets the rules:

- **New version.** A change to a Must requirement, a new feature or a cut needs the project owner's approval.
  It starts a new version heading and links the pull request where the owner approved it.
- **Same version.** Wording fixes, new acceptance criteria and changes to Should or Could requirements are listed
  under the current version.
- **IDs.** An ID is never reused or renumbered. A dropped requirement keeps its row, its statement starts with
  "Withdrawn:" and says why, and the entry here names it.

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
