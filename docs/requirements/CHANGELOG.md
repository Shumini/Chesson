# Requirements change log

Every change to [requirements.md](requirements.md) gets an entry here, newest first, in the same pull request.
Section 3.6 of the requirements sets the rules:

- **New version.** A change to a Must requirement, a new feature or a cut needs the project owner's approval.
  It starts a new version heading and links the pull request where the owner approved it.
- **Same version.** Wording fixes, new acceptance criteria and changes to Should or Could requirements are listed
  under the current version.
- **IDs.** An ID is never reused or renumbered. A dropped requirement keeps its row, its statement starts with
  "Withdrawn:" and says why, and the entry here names it.

## 1.8 (2026-12-25)

The project owner decided on 23 and 25 December 2026, in the project chat, in which order the phases come, how Chesson
is sold, and that signing in is optional.

- The phases change places. Phase 3 is now several profiles, then the coach and the extras. Phase 4 is phones, sync and
  the start of sales. Sales no longer start after phase 2. FR-SYN-01 to 08, FR-LIC-03, FR-LIC-04, NFR-PERF-11, NFR-SEC-07
  and NFR-FLEX-05 move from phase 3 to 4, FR-LIC-01, FR-LIC-02, FR-LIC-07 and NFR-LEG-04 from 2 to 4, and FR-RPT-12 and
  FR-COA-01 to 05 from 4 to 3. Sections 1, 2, 6, 7 and 8 follow.
- New Must requirement for phase 3: FR-APP-19, several player profiles in one installation. It answers Q-13. A-6 follows.
- New Must requirements for phase 4: FR-SYN-09, an optional sign-in with Google or Apple, and FR-SYN-10, signing out and
  deleting the account in the app.
- Must change: FR-SYN-01. Devices sync after signing in on each and confirming the new one on a device that syncs
  already. Before, they paired without an account. FR-SYN-08, the sync file, is the way without an account.
- Must change: FR-LIC-03 and FR-LIC-04. On phones the app is free, and training needs a subscription. It answers Q-2.
  On computers a one-time licence stays (FR-LIC-01).
- C-3 follows: Chesson still works without an account and without a server, and only the optional sign-in, sync and the
  check of a licence or subscription may use one. NFR-PRIV-02 and NFR-REL-05 name what that adds.
- Q-1, what a desktop build does without a key, is open again, because it belongs to the prices.
- UF-13 and UF-14 follow. The document has 182 functional requirements now, and 264 in all.

## 1.7 (2026-12-25)

The project owner asked on 23 December 2026 for reviews that are far more efficient at the same quality, and for an
engine that doesn't run without an end ([#119](https://github.com/Shumini/Chesson/issues/119)).

- Must change: FR-REV-02 asks for one engine line on every move, and for the top three only where the player made a
  mistake. Approved by the project owner on the same day.
- Must change: FR-ANA-01 has a time for each position, 30 seconds unless the player chooses another or none. Approved by
  the project owner on the same day.
- Must change: by the acceptance criterion of FR-REV-01, the node count of a quick review is the smallest that keeps the
  quality of the labels, and no longer the largest that fits into the time budget. Approved by
  the project owner on 25 December 2026 (decision card in the project thread: "Same quality, 4 times less work").
- DI-8 is now only the time of a review on the reference and floor machines, since the node count is set.

The project owner asked on 25 December 2026, in the project thread, to call the list of games History, and to have a
section of its own for the game that is being reviewed, with a way back to it from History.

- Must change: FR-APP-01 has five primary destinations, Today, History, Review, Train and Analyze, instead of four. Ctrl
  or Cmd+1 to 5 opens them. FR-APP-17, the menu bar of macOS, follows.
- New Should requirement for phase 1, which now has 167 requirements: FR-REV-25, the last review on its tab and the way
  back to it.
- What is about all games moves to History with the list: import, bulk analysis (UF-11) and, in phase 2, the player
  report (UF-12). FR-PLY-06, UF-03, the glossary and the tables of areas and features follow.

## 1.6 (2026-12-23)

The project owner asked on 23 December 2026 for a preview of the match before its review
([#117](https://github.com/Shumini/Chesson/issues/117)) and for a mark on every move, book moves included
([#116](https://github.com/Shumini/Chesson/issues/116)). A tester's wishes from the same day fill in how both look: a
window in front of the review, and seals of wax.

- New Should requirement for phase 1: FR-REV-22, the recap in front of a review. UF-03 follows.
- Should change: FR-UI-03 asks for the kind of every move, as a seal with a sign of its own. Before, only Brilliant,
  Great, Inaccuracy, Mistake and Blunder had a sign, and words stood only in the summary. It replaces decision 5 of the
  art direction. `docs/spec/scoring.md` says what a Book move is.

A tester compared reviews with those of Chess.com on 24 December 2026 and asked for labels that agree with them, for a
button that shows the best move, for explanations in chess words, and for arrows that show what a move leads to. The
project owner approved all of it on 25 December 2026 (decision card in the project thread: "Yes, merge as it is"):

- New Should requirements for phase 1, which now has 166 requirements: FR-REV-23, a button that shows the best move, and
  FR-REV-24, arrows for what an explanation says, which the player can hide.
- New label Miss, in FR-UI-03 and the glossary: the player let go what the other side had just given.
- The rules of the labels in `docs/spec/scoring.md` (version 4) follow what Chess.com publishes about its own. FR-REV-03
  itself doesn't change.
- UF-03, step 1: the moves come before the summary, which is on a second tab. Step 3: the arrows
  show the best move and the other side's answer. The arrow of the move that was played is gone, because the marked
  squares and the seal show that move already.

## 1.5 (2026-12-23)

The project owner approved one "Your profile" section in Settings on 23 December 2026, after a tester took the "Your
names" box for a Chess.com or Lichess name ([#96](https://github.com/Shumini/Chesson/issues/96)). Pull request:
[#112](https://github.com/Shumini/Chesson/pull/112).

- New Must requirement for phase 1, which now has 163 requirements: FR-APP-18, one section with the player's name,
  their accounts and the names they play under at clubs and tournaments.
- UF-02 and the glossary's "Profile" follow.
- Must change: FR-APP-09 gains an index of the sections in Settings, from which each opens with one click, tap or key
  press. The project owner [asked for it](https://github.com/Shumini/Chesson/issues/96#issuecomment-7988500917) on the
  same day, because the right section was hard to find on one long page.
- Must change: the acceptance criterion of FR-APP-15 no longer names cargo-about. The list of licences comes from our own
  tool, with full texts, and covers every row of `THIRD_PARTY.md`. The project owner chose this on the same day (decision
  card in the project thread: "Yes, our own tool"). Why: [ADR 0025](../adr/0025-licence-list.md).
- Should change: FR-UI-06 names Google Sans Flex with rounded ends instead of Inter. The project owner found Inter hard to
  like after testing the app, and chose Google Sans as the most readable one on the same day (in the project thread).
- Unchanged: several profiles stay a decision for phase 3 (Q-13), and there is no online Chesson account.
- FR-APP-11, a Should, also names the open analysis. Closing the app lost it in the first test.
- Q-15: a Blunder starts at 20 lost points of win% instead of 30, and so does the blunder check (FR-PLY-05), which uses
  the same threshold. The project owner chose this on the same day (decision card in the project thread: "Yes, from
  20%"), after 30 marked only the gravest mistakes in 50 reference games.
- Tuning after the first test on a laptop: A-12 gives the engine all physical cores but one, instead of all logical ones
  but one. On a processor with 8 cores and 16 threads that is 7 instead of 15. NFR-SAFE-01 is unchanged.

## 1.4 (2026-12-23)

The project owner decided two points that the review of the project had left open, on 22 December 2026 (decision cards
in the project thread: "Keep all eight words" and "Small, on the pawn's column"), and a third one on 23 December 2026
([in #94](https://github.com/Shumini/Chesson/issues/94#issuecomment-7988431435)). Pull request:
[#112](https://github.com/Shumini/Chesson/pull/112).

- Must changes:
  - C-8 and NFR-LEG-03: ordinary chess words for a move are allowed, so the eight labels keep their names. The ban on
    the brands, texts, artwork and sounds of other sites stays.
  - FR-UI-02: the promotion chooser may lie on the board, on the promotion file, over at most four squares. Nothing
    else may.
  - FR-TAC-09: where the Lichess database has fewer than 200 puzzles of a theme in a rating band, the starter pack has
    all of them. That is so in 339 of the 1,606 combinations.
- Corrections after the same review, in which no Must asks for something new:
  - Recorded decision: NFR-SEC-04 now says what Q-19 decided, an unsigned first Windows beta and signed Windows builds
    before v1.0. The long-lead task for Windows signing moves to phase 2 with it. Q-19 pointed to D-14 and now points
    to D-13, code signing.
  - New acceptance criterion: a quick review (FR-REV-01) searches every position to one fixed node count, stored with
    the analysis. The glossary's "Quick pass" follows. The number is still to be measured: DI-8,
    [#91](https://github.com/Shumini/Chesson/issues/91).
  - TD-7 gains skewers and discovered attacks, which FR-REV-21 is tested on.
  - Wording: the glossary's "Sub-rating" lists the seven areas of FR-RPT-02. FR-RPT-02 names the report spec, as A-11
    and DI-3 do. Q-15 points to FR-PLY-04 instead of FR-PLY-03. The banner and the risk about phase 1 no longer
    repeat numbers that go stale.
  - `docs/spec/scoring.md` lists the symbol of each label, which FR-UI-03 is inspected against.

## 1.3 (2026-12-22)

The project owner approved two additions after a check of the app against
[Apple's guidelines](https://claude.ai/artifact/B49xgVeE93TFopxLzKBZYA) on 22 December 2026 ("Add both", in the
project thread). Pull request: [#86](https://github.com/Shumini/Chesson/pull/86).

- New Must requirements, both for phase 1, which now has 162 requirements:
  - FR-APP-17: a full menu bar on macOS ([#80](https://github.com/Shumini/Chesson/issues/80)).
  - FR-UI-11: an app icon in the approved style and in each system's format
    ([#81](https://github.com/Shumini/Chesson/issues/81)).
- Should change: NFR-PERF-08 sets the size limit of the desktop installers, now that the first builds with Stockfish
  are measured: 100 MB each, and 180 MB for the AppImage. The project owner's side
  [agreed](https://github.com/Shumini/Chesson/issues/98#issuecomment-7975748626).

## 1.2 (2026-12-22)

The project owner approved the recommended answers of the
[Phase 1 plan](https://claude.ai/artifact/AsMC93N33zYJJaTpsbdwiA) on 22 December 2026 ("Yes let's go with the
recommended plan start", in the project thread). Pull request: [#68](https://github.com/Shumini/Chesson/pull/68).

- Must changes:
  - NFR-I18N-02, FR-APP-02 and FR-APP-09: the beta ships in English. French, Spanish and Arabic, and the choice of
    language, move to phase 2. NFR-I18N-02 moves to phase 2 with them, so phase 1 has 160 requirements and phase 2
    has 68. UF-01 step 1 follows.
  - NFR-I18N-04: gains the mirrored layout, so that phase 1 still prepares for Arabic.
  - NFR-FLEX-01: the oldest macOS is 13.3 instead of 13, because Tailwind CSS 4 needs Safari 16.4.
  - NFR-FUNC-06: the FSRS check starts in phase 2, with the feature it checks. Glicko-2 stays in phase 1.
- Should change: NFR-PERF-08 no longer sets 40 MB for the desktop installer. Stockfish ships inside it, and the
  limit is set once the first such build is measured
  ([#5](https://github.com/Shumini/Chesson/issues/5)).
- Decided: Q-7, Q-9, Q-10, Q-12, Q-13, Q-14, Q-18, Q-19, Q-20 and Q-23, each with its recommended answer.
- Dependencies: D-2 no longer lists pgn-reader, which ADR 0012 replaces
  ([#66](https://github.com/Shumini/Chesson/issues/66)).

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
