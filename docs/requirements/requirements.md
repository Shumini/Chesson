# Chesson requirements, methodology and user flows

> **Source of truth.** This file is the approved requirements baseline for Chesson. The Version line in section 1 says
> which version it is, and the change log what each version changed. Version 1.0 was imported from revision 41 of the
> [reviewed document](https://claude.ai/artifact/YbY3Aw9YFiopPTNtu2DGfQ). The only edits at the import were the version
> line and four diagrams, which stay in that document and are linked from here. The repository copy is canonical: it
> changes only by pull request, under section 3.6 (Change control), with each change recorded in
> [CHANGELOG.md](CHANGELOG.md). IDs never change, and a dropped requirement is marked Withdrawn. How code, tests, specs
> and pull requests cite IDs: [README.md](README.md).

Chesson is specified here as 182 functional and 82 non-functional requirements, each with a stable ID, a priority, a target phase, a verification method and testable acceptance criteria. Delivery follows a spec-driven, phase-gated iterative method (section 3), and 16 user flows cover every core journey with its error paths (section 7). Questions only Mush can answer are listed at the end.

## 1. About this document

**Purpose.** This is the requirements baseline for Chesson v1 (desktop) and v1 mobile. It turns the master plan ([Chesson: local-first Rust chess app plan](https://claude.ai/artifact/Q3XBZaSXbC47UNGhCmqFaz)) into verifiable statements that code, tests and reviews can be checked against. Where this document and the plan disagree, the plan’s decisions win and this document is corrected.

**Audience.** Mush (owner and approver), Claude sessions that build the app, the design thread, beta testers and future contributors once the repository is public.

**Standards followed.** Requirement wording and quality rules follow ISO/IEC/IEEE 29148:2018. Non-functional requirements are grouped by the ISO/IEC 25010:2023 product quality model (nine characteristics, including Safety, added in 2023). Accessibility targets WCAG 2.2 AA.

**Version.** 1.8, 25 December 2026 (1.0 approved 18 December 2026). Changes go through the change process in section 3.6 and are listed in [CHANGELOG.md](CHANGELOG.md).

### 1.1 Scope

| In scope for v1 | Out of scope for v1 |
| --- | --- |
| Desktop app for Windows, macOS and Linux (phases 1 and 2) | Online play against people, matchmaking, leaderboards |
| Several player profiles in one installation (phase 3) | Any feature that forces an account, except sync and moving a subscription to another device |
| iOS and Android apps, optional sign-in and sync between devices (phase 4) | Game storage in the cloud that anyone but the player can read |
| Game import from Chess.com, Lichess, PGN files, folders and clipboard | Beginner content: rules, board setup, piece guides |
| Game review, player report, daily plan | Novelty mini-games, Elo calculator, chess clock |
| Tactics, Woodpecker, openings, endgames, bots, vision drills | Chessigma’s brand, wording, labels, course text or benchmark data |
| Analysis board, personal games database, opening explorer | Browser extension and public developer API |
| One-time licence for computers; free phone apps with a subscription for training (phase 4) | Ads, telemetry, a subscription on computers |
| Coach chat grounded in engine facts (phase 3) | Cloud-only AI features with message caps |

### 1.2 How to read a requirement

Every requirement has the fields below. IDs never change once published; a dropped requirement is marked Withdrawn, never renumbered.

| Field | Meaning |
| --- | --- |
| ID | `FR-<area>-<nn>` for functional, `NFR-<quality>-<nn>` for non-functional, `UF-<nn>` for user flows. Areas are listed in section 4. |
| Statement | One testable “shall” sentence. No “and/or”, no “user-friendly”, no unmeasurable words. |
| Priority | MoSCoW: **M** must (release blocked without it), **S** should (ship without it only with Mush’s approval), **C** could (nice to have), **W** won’t in v1 (recorded so it is not forgotten). |
| Phase | 1 desktop MVP and public beta, 2 training on the desktop, 3 profiles, coach and extras, 4 phones, sync and sale (v1.0). |
| Verify | **T** automated test, **D** demonstration on a real build, **I** inspection of code, docs or settings, **A** analysis or measurement. |
| Acceptance | Given/When/Then criteria, or a measurable threshold, that decide pass or fail. |
| Trace | The plan feature (`P-nn`, section 6) the requirement comes from. |

### 1.3 Glossary

| Term | Meaning |
| --- | --- |
| History | The tab with all games in the library. The way to the game that was reviewed last is above them. |
| Review | Engine analysis of one game: per-move evaluation, labels, accuracy and explanations. The tab of this name holds the game that is being reviewed. |
| Quick pass / deep pass | A fast review with a fixed number of nodes per position, then an optional background review at a user-chosen depth or time. |
| Label | Move grade: Brilliant, Great, Best, Excellent, Good, Inaccuracy, Mistake, Miss, Blunder. Defined by win-probability loss in `docs/spec/scoring.md`. A Miss is a Mistake or a Blunder by its size that only lets go what the other side had just given. |
| Win% | White’s win probability from 0 to 100, converted from centipawns by the published scoring model. |
| Motif | A detected tactical pattern on a move: fork, pin, skewer, hanging piece, mate threat, discovered attack and others. |
| Card | One item scheduled by FSRS spaced repetition: an opening line, a Woodpecker puzzle or a personal mistake. |
| Data pack | A downloadable, hash-verified bundle: puzzles, opening names, tablebases, bot weights, LLM model. |
| Store family | One purchase channel: desktop licence key, Apple App Store or Google Play. |
| Profile | A person’s local data file, which can link several online accounts (for example a Chess.com and a Lichess username). Its name, accounts and club names are the “Your profile” section of Settings (FR-APP-18). It is not an online account. |
| Sub-rating | A 0 to 3000-style score for one skill area in the player report: Openings, Tactics, Piece safety (blunders), Conversion, Defence, Endgames, Time use. |

### 1.4 Test data sets

Acceptance criteria refer to these fixed, versioned data sets, kept in the repository or generated by a script in it.

| ID | Content |
| --- | --- |
| TD-1 | Large profile: 50,000 standard games of one player (mean 80 plies) with quick reviews and motif records, the full puzzle pack and 5,000 puzzle attempts. |
| TD-2 | PGN corpus: 10,000 Lichess database games (CC0) with comments, variations, NAGs and `%clk`, plus 100 deliberately malformed games mixed in. |
| TD-3 | Benchmark game: a fixed 40-move game with its expected labels and critical moments. |
| TD-4 | API mocks: local servers imitating the Chess.com and Lichess APIs, able to answer 200, 304, 401, 404, 410, 429 (with and without Retry-After), 5xx, slow, truncated and dropped responses. |
| TD-5 | Fake engine: the scriptable fake UCI engine from Phase 0, able to answer, hang, crash or send malformed lines. |
| TD-6 | Label benchmark: at least 300 games whose move labels strong players agreed (owner: Q-9). |
| TD-7 | Motif set: at least 50 positions per motif (fork, pin, skewer, hanging piece, discovered attack, mate threat) with expected motif records. |

## 2. Product context

Chesson exists so that a player rated 800 or more can find out, from their own games, what loses them points, and then fix it in 15 to 30 minutes a day, offline, without a subscription. Everything below is judged by one question from the plan: does it make the player win more games?

### 2.1 Problem today

Players who want to improve today stitch together four or five tools. They review games on a website whose engine runs in the browser at low depth, one game at a time, with move grades whose formula is not published. Their best training (own-mistake puzzles, opening drills, conversion practice) sits behind a monthly subscription, and their data lives on someone else’s server. The desktop apps on offer wrap the live website, so they do not work offline, and some ship unsigned on Windows.

### 2.2 Product goals

| ID | Goal | How we will know (target at v1.0) |
| --- | --- | --- |
| G-1 | Turn the player’s own games into a clear diagnosis | Report available after 20 analysed games; each of its findings links to the games and moves behind it |
| G-2 | Turn the diagnosis into daily practice that fits in 15 to 30 minutes | Today plan generated in under 1 s; every task states why it was chosen |
| G-3 | Be faster and deeper than browser-based review | Quick review of a 40-move game under 4 s on 8 cores; deep pass at any depth, in the background |
| G-4 | Respect the player: private, offline, owned data | Zero network calls outside the allow-list; every feature works offline once packs are present; full export at any time |
| G-5 | Stay simple for a strong audience | 4 tabs; first useful screen within 2 minutes of first launch; no beginner content |
| G-6 | Be trustworthy and professional | Signed builds on all OSes, published scoring spec, WCAG 2.2 AA, 4 languages including one right-to-left |

_Figure: improvement loop · 6 steps. The drawing is in the [reviewed document](https://claude.ai/artifact/YbY3Aw9YFiopPTNtu2DGfQ)._

The loop is the product: games become reviews, reviews become a ranked list of weaknesses, and Today turns the top weaknesses into a short daily plan whose results feed back into the report.

### 2.3 Personas

Three personas cover the 800+ audience. Each has the jobs the app must do for them; requirements trace back to these jobs.

| Persona | Who | Plays | Top jobs for Chesson | Frustrations to avoid |
| --- | --- | --- | --- | --- |
| **The Climber** (primary) | Club or online player, 800 to 1600, 25 to 40, plays most evenings | Online rapid and blitz, 20 to 60 games a week | Know why they lose; drill the patterns they keep missing; stop hanging pieces | Long lessons, generic puzzles, paying monthly for basics |
| **The Competitor** | Tournament player, 1600 to 2200, prepares for events | OTB classical plus online, games in PGN from scoresheets or DGT boards | Prepare and memorise a repertoire; deep analysis of key games; search own database by position | Shallow engines, no offline mode, data locked in a website |
| **The Commuter** | Returning adult, 1200 to 1800, little free time, phone first | Online on phone, short sessions | A ready-made 15-minute plan on the phone; progress synced from desktop | Setup work, nagging streaks, battery drain |

A fourth group matters for accessibility: blind and low-vision players (any rating), who need full keyboard and screen-reader play. Their needs are covered by the accessibility requirements rather than a separate persona.

### 2.4 Stakeholders and external systems

| Category | Stakeholder or system | Interest or role |
| --- | --- | --- |
| Internal, human | Mush | Owner, seller of record, final approver of scope, releases and spending |
| Internal, human | Claude (builder) | Writes code, tests, docs and design; runs reviews before Mush sees a change |
| Internal, human | Chess content reviewer | Strong player (Mush or a beta tester) who spot-checks opening, endgame and bot content |
| External, human | Players (the three personas) | Primary users |
| External, human | Beta testers, translators, contributors | Feedback, translations, pull requests once public |
| External, system | Chess.com Published-Data API | Source of the player’s games; serial requests, rate limited |
| External, system | Lichess API | Source of games (NDJSON stream); optional personal token |
| External, system | Stockfish 19 | Analysis engine; sidecar on desktop, linked library on phones |
| External, system | Maia-2 model (ONNX) | Human-like move prediction for bots |
| External, system | Lichess open data (CC0) | Puzzles, opening names, optional cached evaluations |
| External, system | Syzygy tablebases and Lichess tablebase API | Perfect endgame play; local files or online fallback |
| External, system | Polar (Paddle as fallback) | Merchant of record for desktop licence keys and EU VAT |
| External, system | Apple App Store, Google Play | Phone distribution and purchase |
| External, system | GitHub Releases | Installers, update manifest and data packs |
| External, system | OS keychain, OS notifications, file system | Secret storage, alerts, files and watched folders |
| External, system | iroh relays | Fallback path for device-to-device sync when no direct path exists |
| External, system | LLM provider or local model (phase 3) | Optional coach chat; never a source of chess facts |

### 2.5 Constraints

- **C-1** Core logic in Rust (1.100, edition 2024) in crates; Tauri commands only validate input, call a crate and map the result; the UI only renders and forwards intent. UI stack: Tauri 2, Svelte 5, SvelteKit 3 as a static app, Tailwind CSS 4 tokens, shadcn-svelte on Bits UI, chessground with Chesson’s own keyboard and screen-reader layer. Decided.
- **C-2** Licensed GPL-3.0-or-later; every dependency and asset must be GPL-compatible (`deny.toml` enforces the allow-list for code).
- **C-3** Chesson works without an account and without a Chesson server. Only the optional sign-in, sync and the check of a licence or subscription may use one. No telemetry and no ads. The only subscription is the one for training on phones. Network use is limited to imports, data packs, updates, licence and subscription checks, the optional sign-in, sync between the player’s own devices, and a model provider the player configures.
- **C-4** iOS forbids spawning processes and long background work, so the iPhone build links Stockfish as a library and excludes user UCI engines, overnight bulk analysis, watched folders and the local LLM (Android parity: Q-17).
- **C-5** One builder (Claude) and one reviewer (Mush), who judges behaviour rather than reading every line. Process overhead must be near zero and automated verification is preferred for every requirement.
- **C-6** Seller is the project owner as an individual in the EU: EU consumer, VAT and trader-disclosure rules apply; Windows signing is limited to SignPath Foundation or an individual certificate.
- **C-7** Chess.com requests are strictly serial and carry a User-Agent that names the app.
- **C-8** No brand assets, text, label names, mascots, course text, persona names, piece designs, sounds or move glyph artwork of Chessigma or Chess.com; no real people’s names in personas. Ordinary chess words, such as Brilliant, Great or Blunder for a move, are not label names in this sense.
- **C-9** Design rules from the plan and the art direction's layout rules: 4 px spacing scale, six type sizes and four weights (400, 500, 600, 700), tokens only, minimum window 960 × 640 px, the board the largest square that fits beside a panel of 320 to 560 px (or above one at least 320 px tall), one primary action per screen.
- **C-10** A phase gate passes only when its gate flows pass end-to-end on all three desktop OSes, budgets hold and the accessibility pass is clean (section 3.3).
- **C-11** The repository is public before the Phase 1 beta.
- **C-12** Data packs are never bundled in installers; they download on first need.

### 2.6 Assumptions

Each assumption holds until the question it names is answered.

- **A-1** Hardware. Floor: a 2020 laptop with 4 cores and 8 GB RAM. Reference desktop: a 2022 mid-range laptop with 8 cores (for example Apple M2 or Ryzen 7 6800U), 16 GB RAM and an NVMe SSD, on mains power. Reference phones (phase 4): iPhone 13 and a 2022 mid-range Android with 6 GB RAM. Exact machines: Q-11.
- **A-2** Chess.com and Lichess keep their public game-export and tablebase APIs available on roughly current terms.
- **A-3** Players are online at least once to download data packs; after that the app is fully usable offline.
- **A-4** Most players have at least 20 online games to import; those with fewer still get puzzles and openings while the report waits for data.
- **A-5** Players know the rules and standard algebraic notation; no rules teaching is needed.
- **A-6** One player profile per installation in phases 1 and 2, and several from phase 3 (FR-APP-19, Q-13). Each can have several online accounts and OTB names linked to it.
- **A-7** The plan’s day starts at 04:00 local time, so late-evening sessions count for the same day (Q-14).
- **A-8** A new puzzle rating starts at Glicko-2 1500, deviation 350, volatility 0.06, unless seeded from imported online ratings (decided at build time).
- **A-9** The puzzle rating has stalled, and Woodpecker is offered, when it gained 25 points or fewer over the last 150 rated attempts.
- **A-10** A “won position” for Win this position is win% 80 or more (about +4 pawns) for the player, who then did not win (Q-15).
- **A-11** The performance-rating formula goes into `docs/spec/scoring.md` in phase 1; sub-rating formulas go into a new versioned `docs/spec/report.md` in phase 2.
- **A-12** Default tuning values where the plan gives none: plan length 20 minutes; engine threads = physical cores minus 1, hash = 1/8 of RAM up to 2,048 MB; 3 engine lines; deep pass depth 22; import every 6 hours; one automatic backup a day, 7 kept; FSRS retention 0.90; 10 new opening cards a day; battery threshold 20%. Tuned after beta feedback.
- **A-13** Bot games are left out of report statistics by default; a setting includes them (Q-22).
- **A-14** Mush provides the real devices and assistive-technology set-ups for manual checks: NVDA (Windows), VoiceOver (macOS, iOS), Orca (Linux), TalkBack (Android).

### 2.7 Dependencies

| ID | Dependency | Needed for | If missing |
| --- | --- | --- | --- |
| D-1 | Stockfish 19 (GPL-3.0), sidecar on desktop, library on phones | All analysis | No review or analysis |
| D-2 | shakmaty, shakmaty-syzygy (GPL-3.0) | Rules, move notation, tablebase probing | Core blocked |
| D-3 | Tauri 2.13 and plugins (updater, fs, dialog, store, notification, deep link); tauri-specta 2 (release candidate) | Shell, typed IPC, updates | API churn; versions pinned |
| D-4 | chessground 10, shadcn-svelte on Bits UI, LayerChart, TanStack Virtual, Paraglide JS 3 | Board, components, charts, lists, translations | UI work grows |
| D-5 | SQLite through rusqlite (bundled), WAL, FTS5 | All storage | None (bundled) |
| D-6 | ort 2.0 (release candidate) and Maia-2 weights in ONNX (MIT) | Human-like bots | Play area blocked |
| D-7 | Lichess open data (CC0): puzzles, chess-openings, evaluations | Puzzles, opening names, eval cache | Tactics blocked |
| D-8 | Syzygy tablebase files and the Lichess tablebase API | Endgames | Endgame drills blocked |
| D-9 | Chess.com Published-Data API; Lichess API | Online import | PGN import still works |
| D-10 | GitHub repository, Actions and Releases; Cloudflare R2 as fallback host | CI, installers, updates, packs | Releases blocked |
| D-11 | OS webviews: WebView2, WKWebView, WebKitGTK, Android System WebView | UI rendering | Unsupported systems (NFR-FLEX-04) |
| D-12 | OS keychains: Windows Credential Manager, Apple Keychain, Secret Service, Android Keystore | Secret storage | Tokens cannot be kept |
| D-13 | Code signing: Apple Developer Program; SignPath Foundation or an individual certificate; a GPG key | Signed installers and updates | Security warnings (Q-19) |
| D-14 | Merchant of record: Polar, Paddle as fallback | Desktop sales and keys | Sales stop; the app keeps working |
| D-15 | App Store and Google Play accounts in Mush’s name | Phone release | Phase 4 blocked |
| D-16 | iroh 1.x and its relays | Sync | Sync files remain the fallback (FR-SYN-08) |
| D-17 | llama.cpp bindings or mistral.rs with a small model, or a provider the player chooses | Coach chat | Deterministic explanations remain |
| D-18 | Mush’s time for reviews, device tests and release approval | Every release | Releases slow down |
| D-19 | A strong player to check chess content (Q-7) | Openings, endgames, bot personas | Content release delayed |
| D-20 | Weblate or a similar translation platform | Languages beyond the first four | Fewer languages |

## 3. Engineering methodology

**Recommendation: a hybrid we call phase-gated, spec-driven iteration.** Phases with hard exit gates give the plan its fixed shape (like waterfall, where it helps: signing, stores, legal). Inside each phase, work moves as small feature slices with a fixed appetite (from Shape Up), each written as a short spec before code (spec-driven development), pulled one at a time through a review queue with a work-in-progress limit (Kanban), and verified at the level it was specified (V-model). Pure Scrum and pure waterfall both fit a one-builder, one-reviewer project badly, for the reasons below.

### 3.1 What is different about this project

- **The bottleneck is review, not coding.** Claude writes code in hours; Mush reviews and tests on real devices when free. The method must protect Mush’s attention, not estimate developer days.
- **The builder has no memory between sessions.** Each session must start from written context: the spec, the requirement IDs, the plan, `CLAUDE.md` and project memory. Specs are not paperwork here; they are the builder’s working memory.
- **Some work has long, fixed lead times.** Apple enrolment, Windows signing, store review and merchant onboarding take days to weeks and must be started early, which favours planned gates.
- **Chess quality needs tuning against data.** Labels, report scores and bot realism need benchmark sets and iteration, which favours short feedback loops.
- **There is no team.** Ceremonies designed for 5 to 9 people (daily stand-up, sprint planning poker, retrospectives with a facilitator) add cost and no value.

### 3.2 Options compared

Scored 1 (poor) to 5 (strong) for this project.

| Method | Fits one builder and one reviewer | Handles fixed lead times | Fast feedback on UX and chess quality | Keeps AI sessions on track | Overhead | Verdict |
| --- | --- | --- | --- | --- | --- | --- |
| Waterfall | 3 | 5 | 1 | 4 | 3 | Too slow to learn; UX and scoring would be fixed before anyone uses them |
| V-model | 3 | 4 | 2 | 4 | 3 | Keep its idea: each spec level has a matching test level |
| Scrum | 1 | 2 | 4 | 2 | 1 | Built for teams; velocity and sprint ceremonies mean nothing for an AI builder |
| Kanban | 4 | 2 | 4 | 2 | 5 | Keep its WIP limit and flow; alone it gives no gates or scope control |
| Shape Up | 4 | 3 | 4 | 3 | 4 | Keep fixed appetite and shaped pitches; six-week cycles are too long here |
| Spec-driven development | 5 | 3 | 3 | 5 | 4 | Keep as the core of each slice; watch for instruction bloat |
| **Hybrid (recommended)** | **5** | **5** | **4** | **5** | **4** | Gates for the big shape, slices for the daily work |

Spec-driven development is now an established practice for AI coding agents: GitHub’s [Spec Kit](https://github.github.com/spec-kit/) runs Specify, Plan, Tasks, Implement as linked markdown artifacts. Thoughtworks placed it in “Assess” on its [Technology Radar](https://www.thoughtworks.com/radar/languages-and-frameworks/github-spec-kit) in April 2026 and warned of instruction bloat, context rot and verbose output. So we adopt the idea with lean, short specs, not the full toolkit. Fixed appetite and shaping come from Basecamp’s [Shape Up](https://basecamp.com/shapeup/0.3-chapter-01).

### 3.3 How the method works

**Level 1: phases and gates (months).** Phases 0 to 4 from the plan. A phase ends only when its gate passes: all its Must requirements verified, its user flows passing end-to-end on all target OSes, performance budgets met, accessibility pass clean, no open Severity 1 or 2 bugs, and Mush’s sign-off on a beta build. Long-lead tasks for the next phase (accounts, certificates, store listings) start one phase early.

**Level 2: feature slices (days).** Each phase is cut into slices of one user-visible capability, for example “import from Lichess” or “Woodpecker cycle”. A slice has an appetite: at most 5 pull requests and one review session from Mush. If it does not fit, it is cut smaller or its scope is reduced, never extended silently.

**Level 3: the slice loop (hours).**

1. **Shape.** Write `docs/specs/<slice>.md` (one page): the requirement IDs it covers, the user flow, the screens and states, edge cases, what is out of scope, and the tests that prove it.
2. **Plan.** Note the crates, IPC commands, tables and components touched; record any lasting decision as an ADR.
3. **Build test-first.** Rust core first with unit and property tests (test-driven for `chess-core`, `analysis`, `training`), then the UI with Storybook states.
4. **Self-review.** Claude’s code, security, design and accessibility reviews; fix everything they find.
5. **Pull request.** Small, with screenshots and the requirement IDs in the description; CI green on Windows, macOS and Linux.
6. **Mush reviews.** On the beta build, judging behaviour; merge or comment.
7. **Release.** Merged work goes to the beta channel weekly; the requirement status in the traceability matrix is updated.

**Flow limits.** At most 2 pull requests waiting for Mush at once. When the queue is full, Claude works on tests, docs, benchmarks or the next spec, never on piling up more unreviewed code.

_Figure: delivery method · 5 phases, 7-step slice loop. The drawing is in the [reviewed document](https://claude.ai/artifact/YbY3Aw9YFiopPTNtu2DGfQ)._

The outer row is the plan’s phases with their gates; the inner loop is how every feature slice moves from a one-page spec to the weekly beta.

### 3.4 Quality gates on every slice

- **Definition of ready** (before code): the spec exists, every requirement it covers has acceptance criteria, dependencies are merged, and open questions are answered or logged as issues.
- **Definition of done** (before merge): the plan’s definition of done, plus the slice’s acceptance criteria pass as automated tests where marked **T**, and its requirement rows in the traceability matrix show the test names.

### 3.5 Cadence and rituals, sized for two

| Ritual | When | Output |
| --- | --- | --- |
| Slice spec review | Before each slice, async in the PR or thread | Mush approves or edits scope in minutes |
| Beta build | Weekly from Phase 1 | Release notes listing slices and requirement IDs |
| Phase review | At each gate | Gate checklist, demo build, go or no-go from Mush |
| Retrospective | At each gate | Three bullets in project memory: keep, change, drop |
| Risk review | At each gate | Risk table in the plan updated |

### 3.6 Change control

This document is the baseline. A change to a Must requirement, a new feature or a cut needs Mush’s approval and a new document version. Wording fixes, new acceptance criteria and Should or Could changes are made by Claude and listed in the change log. Every deferral becomes a GitHub issue with a “done when”, never a silent workaround.

### 3.7 Risks of this method and their guards

| Risk | Guard |
| --- | --- |
| Specs grow long and sessions lose focus (instruction bloat) | One-page spec limit; `CLAUDE.md` under 200 lines; detail lives in tests, not prose |
| Review queue becomes a pile | WIP limit of 2; slices sized to one review session |
| Gates slip because a long-lead task started late | Long-lead tasks are listed per phase and started one phase early (section 8) |
| Scoring or bot quality drifts | Benchmark sets in CI with thresholds; a change that lowers agreement fails the build |

## 4. Functional requirements

The functional requirements are grouped into 18 areas that follow the five tabs, then the shared platform areas, then board accessibility (ACC) and the art direction rules (UI). Columns: **Pri** is MoSCoW priority, **Ph** the phase it ships in, **Ver** the verification method (T test, D demo, I inspection, A analysis), **Trace** the plan feature from section 6. “The app” means the Chesson application on every platform unless a row says desktop or phone.

| Code | Area | Tab | Requirements |
| --- | --- | --- | --- |
| APP | Shell, first run, navigation, settings | All | 19 |
| IMP | Game import | History (background) | 14 |
| REV | Game review and bulk analysis | Review, History | 25 |
| RPT | Player report | History | 13 |
| TOD | Daily plan | Today | 10 |
| TAC | Tactics: rated, own mistakes, rush, Woodpecker | Train | 12 |
| OPN | Opening repertoire and drills | Train | 10 |
| END | Endgames with tablebases | Train | 5 |
| PLY | Play against human-like bots | Train | 8 |
| VIS | Vision drills | Train | 3 |
| ANA | Analysis board | Analyze | 9 |
| DB | Personal games database and explorer | Analyze | 6 |
| DAT | Data packs, backup, export, privacy controls | Settings | 9 |
| SYN | Optional sign-in and sync between devices | Settings | 10 |
| LIC | Purchase, licence and updates | Settings | 7 |
| COA | Coach and phase 3 extras | Review, Train | 5 |
| ACC | Board accessibility | All | 6 |
| UI | Visual and interaction rules from the art direction | All | 11 |

### 4.1 APP: shell, first run, navigation and settings

| ID | Requirement | Pri | Ph | Ver | Acceptance criteria | Trace |
| --- | --- | --- | --- | --- | --- | --- |
| FR-APP-01 | The app shall offer exactly five primary destinations, Today, History, Review, Train and Analyze, plus Settings, in the same order everywhere: a bottom bar in windows under 600 px wide, otherwise a rail on the leading side, replaced by a labelled sidebar only when the board keeps its size and the panel keeps at least 320 px. | M | 1 | T | Navigation shows five primary items in that order on every platform and window size; the bar, rail or sidebar follows the window rule; Ctrl or Cmd+1 to 5 opens each. | P-19 |
| FR-APP-02 | First run shall ask only for optional online usernames, an approximate rating band, a daily time budget (15, 30 or 45 minutes) and, once there is more than one (phase 2, NFR-I18N-02), the language, and every question shall be skippable. | M | 1 | T | A user who skips all questions reaches Today in 3 screens or fewer; no rules, board-setup or piece tutorial appears anywhere. | P-19 |
| FR-APP-03 | After first run the app shall start game import and the starter puzzle pack download in the background and open Today at once. | M | 1 | D | Today is interactive while import and download progress shows in the jobs panel. | P-02, P-20 |
| FR-APP-04 | The app shall provide a command palette (Ctrl or Cmd+K) that lists every navigation target and registered action with fuzzy search. | S | 1 | T | A test enumerates the action registry and finds each entry in the palette; running an entry has the same effect as its button. | P-19 |
| FR-APP-05 | Every frequent action shall have a keyboard shortcut, shown in a shortcuts sheet (?) and rebindable in Settings. | S | 1 | T | Shortcuts sheet lists all bindings; a rebinding persists across restarts and conflicts are refused with a message. | P-19 |
| FR-APP-06 | Features without enough data shall show an explained empty state with the next step, instead of empty screens or hidden errors. | M | 1 | T | Every screen has a tested empty state (Storybook story) whose text names what unlocks it, for example “Report unlocks after 20 analysed games (12 so far)”. | P-19 |
| FR-APP-07 | The app shall show a jobs panel listing running, queued, finished and failed background jobs with progress, pause, resume, cancel and retry. | M | 1 | T | Import, analysis and download jobs appear with live progress; a cancelled job stops within 2 s; a failed job shows its reason and a Retry action. | P-14, P-20 |
| FR-APP-08 | When a job longer than 30 s finishes while the window is unfocused, the app shall send one OS notification, which the user can turn off. | S | 1 | D | Notification appears on Windows, macOS and Linux; with notifications off, none is sent. | P-19 |
| FR-APP-09 | Settings shall cover board theme, piece set, sounds and volume, animation speed, coordinates, move input method, language (from phase 2, NFR-I18N-02), colour theme (light, dark, high contrast, system), text size (100 to 200%, starting from the system's value where there is one), density (on computers only), engine threads and hash, analysis budgets and data folder. Settings shall have an index of its sections, always in view beside the open section, or as a list of its own in windows too narrow for both. | M | 1 | T | Each setting applies without restart (except data folder) and persists across restarts. From the index, every section opens with one click, tap or key press. | P-19 |
| FR-APP-10 | On desktop, a game, report or analysis board shall open in a separate window on request. | C | 2 | D | Two windows show different games and stay in sync with the database. | P-19 |
| FR-APP-11 | The app shall restore window size and position, pane sizes, the last open tab and the open analysis on restart. | S | 1 | T | After restart, layout matches the state at exit within 1 px, and Analyze shows the same moves, position and side. | P-19 |
| FR-APP-12 | The app shall handle `chesson://` links to a game, position or puzzle, and open `.pgn` files from the OS into the import preview. | S | 2 | T | Double-clicking a PGN file opens the import preview; a link with a FEN opens Analyze at that position. | P-19 |
| FR-APP-13 | “Report a problem” shall bundle logs, app version, OS and engine version, show the bundle to the user, and send nothing without explicit consent. | S | 1 | D | The bundle preview lists every file; cancelling sends and saves nothing. | P-19 |
| FR-APP-14 | Destructive actions shall be undoable for 10 s from a toast placed outside the board (FR-UI-02), or confirmed by a dialog that names what will be lost when they cannot be undone. | M | 1 | T | Deleting a game then pressing Undo restores it with its analyses; “Delete all data” requires typing a confirmation word. | P-20 |
| FR-APP-15 | An About screen shall show app version, engine versions, scoring spec version, a link to the source code and all third-party licences. | M | 1 | I | The licence list is generated at build time from the crates and npm packages that ship, holds the full licence texts and covers every row of `THIRD_PARTY.md`. | P-19 |
| FR-APP-16 | Every board in the app shall support drag and drop, click-click, touch and keyboard moves, legal-move hints, last-move and check highlights, a promotion chooser, board flipping, coordinates, and drawn arrows and circles. | M | 1 | T | An illegal drop returns the piece and changes nothing; promotion offers the queen first; right-drag (desktop) or long press (touch) draws arrows and circles and one command clears them. | P-19 |
| FR-APP-17 | On macOS, the menu bar shall hold the standard Mac menus and every action of the app that is not tied to one item on screen. | M | 1 | T | Settings… (Cmd+,) is in the app menu, Import games… (Cmd+O) in File, the five tabs in View, and the keyboard shortcuts in Help; a test finds every action of the command palette (FR-APP-04) in the menu with the same name and shortcut; an action that cannot be used now is greyed out, not hidden; a shortcut runs its action once. | Apple guidelines check, P-19 |
| FR-APP-18 | Settings shall have one “Your profile” section that holds the player’s name, their linked Chess.com and Lichess accounts and the names they play under at clubs and tournaments. An account is linked by its name only, without a login, and a profile can hold several. | M | 1 | T | Each account shows its site beside its name; the club and tournament names say that they are for games from files, and need no site; the player’s name, an account’s name and a club name each show the player’s side in games (FR-IMP-10); all of them survive a restart. | P-19, P-02 |
| FR-APP-19 | One installation shall hold several player profiles, for example for the members of a family. Each profile shall have its own name, linked accounts, games, training progress and settings, and the user shall be able to add, switch, rename and delete profiles. | M | 3 | T | Games, progress and settings of one profile never show in another; switching needs no restart; deleting a profile asks first and changes nothing in the others; with a single profile, the app never asks which one to use. | P-19 |

### 4.2 IMP: game import

| ID | Requirement | Pri | Ph | Ver | Acceptance criteria | Trace |
| --- | --- | --- | --- | --- | --- | --- |
| FR-IMP-01 | The app shall import all games of a linked Chess.com username from the Published-Data API, requesting monthly archives strictly one at a time. | M | 1 | T | Given a username with 1,000 games, all 1,000 are stored; a mocked server sees no parallel requests. | P-02 |
| FR-IMP-02 | The app shall import all games of a linked Lichess username from the streamed export API, using the `since` parameter for later syncs. | M | 1 | T | Given a mocked account of 1,000 games, all are stored; a second sync requests only games after the last stored timestamp. | P-02 |
| FR-IMP-03 | The user may add a Lichess personal token for higher rate limits; the token shall be stored only in the OS keychain. | C | 1 | T | The token never appears in the database, logs or backups (asserted by a test that greps them). | P-02 |
| FR-IMP-04 | Linked accounts shall sync automatically at app start and every 6 hours while running (interval configurable, or off), using conditional requests. | M | 1 | T | With no new games, a sync completes with HTTP 304 responses and adds nothing. | P-02 |
| FR-IMP-05 | Import shall be filterable by time control (bullet, blitz, rapid, classical, daily), rated or casual, date range and variant; standard chess only by default. | S | 1 | T | With “rapid only”, blitz games are skipped and counted as skipped in the import summary. | P-02 |
| FR-IMP-06 | The app shall import PGN from files, folders, drag-and-drop and clipboard, handling files of up to 100,000 games, with a preview of the game count before committing. | M | 1 | T | A 100,000-game PGN imports without exceeding the memory budget (NFR-PERF-07) and shows the count before import. | P-02 |
| FR-IMP-07 | Malformed games shall not stop an import: each is reported with its index, line and reason, and the rest are stored. | M | 1 | T | A fuzz-generated file with 5% broken games imports the valid 95% and lists the broken ones. | P-02 |
| FR-IMP-08 | Re-importing the same game from any source shall not create a duplicate. | M | 1 | T | Importing the same 500 games twice, once by API and once as PGN, leaves 500 games. | P-02 |
| FR-IMP-09 | On desktop, the user may watch folders; new or changed PGN files there are imported automatically. | S | 2 | T | A PGN written to a watched folder is imported within 10 s. Not on iOS (C-4). | P-02 |
| FR-IMP-10 | The user shall be able to mark which player names are “me” across accounts and OTB names, so every game is seen from their side. | M | 1 | T | Games under a second account and an OTB name appear in the report with the correct colour. | P-02, P-03 |
| FR-IMP-11 | On HTTP 429 or 5xx, import shall back off exponentially, show the waiting state and resume without user action. | M | 1 | T | A mocked 429 with Retry-After of 60 s pauses the job 60 s and then completes. | P-02 |
| FR-IMP-12 | Clock times from `%clk` comments shall be stored per move when present. | M | 1 | T | A game with clock comments yields time spent per move matching the PGN. | P-02, P-03 |
| FR-IMP-13 | An interrupted import shall resume after restart without re-downloading completed months or streams. | M | 1 | T | Killing the app mid-import and restarting finishes with no duplicate requests for completed archives. | P-02 |
| FR-IMP-14 | Chess960 games shall be imported and reviewable but excluded from training statistics; other variants are skipped with a count. | C | 2 | T | A Chess960 game opens in review; it does not change any sub-rating. | P-02 |

### 4.3 REV: game review and bulk analysis

| ID | Requirement | Pri | Ph | Ver | Acceptance criteria | Trace |
| --- | --- | --- | --- | --- | --- | --- |
| FR-REV-01 | The app shall run a quick review automatically on the 20 most recent imported games (number configurable) and on any game the user opens. | M | 1 | T | After importing, the 20 newest games show accuracy within the budget of NFR-PERF-02. A quick review searches every position to the same fixed node count, stored with the analysis, so the result does not depend on the speed of the computer. The count is the smallest whose labels agree with a much deeper search as well as those of three lines and 200,000 nodes did. It meets NFR-PERF-02 on the reference and floor machines (A-1), NFR-FUNC-02 is measured at that same count, and `docs/spec/scoring.md` states it. | P-01 |
| FR-REV-02 | For every move the review shall store the evaluation (centipawns or mate), win%, label, best move, the best engine line and move accuracy, and the top 3 engine lines where the move was an Inaccuracy, Mistake, Miss or Blunder. | M | 1 | T | Snapshot tests on 50 reference games match stored values exactly for a fixed node count. | P-01 |
| FR-REV-03 | Labels shall follow the published scoring spec, including Brilliant and Great from multi-PV data, and every analysis shall store the spec version, engine name, version and settings. | M | 1 | T | Benchmark set of labelled games reaches the agreement threshold in NFR-FUNC-02; the stored record names the versions used. | P-01 |
| FR-REV-04 | The review shall show accuracy per side and an estimated performance rating for the game. | M | 1 | T | Values are computed per `docs/spec/scoring.md`; the spec’s worked examples pass as tests. | P-01 |
| FR-REV-05 | The review shall show an evaluation graph of win% by ply, with labelled mistakes marked, phase boundaries shown, and click or keyboard to jump to a move. | M | 1 | T | Clicking a point selects that ply on the board; marks match the labels in the move list. | P-01 |
| FR-REV-06 | The review shall list up to 5 critical moments (largest win% swings and missed wins), each one click from the board. | M | 1 | T | On reference games, critical moments equal the top swings computed by the analysis crate. | P-01 |
| FR-REV-07 | Each Inaccuracy, Mistake and Blunder shall have a plain-language explanation generated only from engine output and detected motifs, for example “Allowed a knight fork on e7 that wins the rook”. | M | 1 | T | Every explanation template has tests; a property test checks that each claim in an explanation is backed by a motif or engine line. | P-01 |
| FR-REV-08 | The user may show the opponent’s threat (their best reply) as an arrow at any move. | S | 1 | T | Toggle shows the engine’s best move for the side not to move. | P-01 |
| FR-REV-09 | The user may explore variations from any move with a live engine and return to the reviewed main line in one action. | M | 1 | T | Exploring and pressing “Back to game” restores the original ply and analysis. | P-01, P-09 |
| FR-REV-10 | The user may request a deep pass at a chosen depth or time per move; it runs in the background and the result is kept beside the quick pass. | M | 1 | T | Both analyses are stored; the review shows the deepest by default with a switch. | P-14 |
| FR-REV-11 | The user may queue many games (by filter or selection) for analysis; the queue runs newest first, survives restarts, can be paused and shows an ETA. | M | 1 | T | Queue of 500 games resumes after a forced quit with no game analysed twice. | P-14 |
| FR-REV-12 | On desktop, the queue may run only when the computer is idle and on mains power, with reduced threads, and may prevent sleep until done. | S | 2 | D | With “idle only”, analysis pauses within 5 s of user activity. Not on iOS. | P-14 |
| FR-REV-13 | Each game shall show its opening name and ECO code and the move where the player left known theory or their repertoire. | M | 1 | T | Opening names come from the Lichess chess-openings data; reference games match expected names. | P-01, P-07 |
| FR-REV-14 | When clock data exists, the review shall show time spent per move and flag moves made with under 10% of the starting time left. | S | 2 | T | A reference game with clocks flags the expected moves. | P-01, P-23 |
| FR-REV-15 | The user may annotate a game with comments, symbols (NAGs), arrows, highlighted squares and variations, saved in the database and exported in PGN. | S | 2 | T | Annotate, export, re-import: all annotations round-trip. | P-18 |
| FR-REV-16 | The user may send any position from a review to training as a custom puzzle or card. | S | 2 | T | The position appears in the user’s own-mistake set with the engine solution. | P-06 |
| FR-REV-17 | When the engine or scoring spec version changes, older reviews shall be marked and offered for re-analysis, and statistics shall never mix versions silently. | M | 2 | T | After a version bump, the report states which share of games uses older analysis and offers “Re-analyse”. | P-01, P-03 |
| FR-REV-18 | The user may turn on “guess first”: at each of their mistakes the engine answer stays hidden until they try a move. | C | 2 | T | With the option on, the best move is revealed only after a try or “Show”. | P-01 |
| FR-REV-19 | Move navigation shall work by keyboard: left and right for moves, up and down for variations, Home and End for start and end. | M | 1 | T | E2E test plays through a game by keyboard only. | P-01, P-19 |
| FR-REV-20 | The user may copy a game’s PGN with annotations, copy a position’s FEN, and export the board as PNG or SVG. | S | 1 | T | Exported PGN re-imports identically; PNG renders the current theme. | P-01 |
| FR-REV-21 | The app shall detect forks, pins, skewers, hanging pieces, discovered attacks and mate threats on every move, and record whether the player found, missed or allowed each. | M | 1 | T | On TD-7, precision and recall are 90% or more per motif; each record stores type, pieces, squares, side and outcome, and feeds FR-REV-07, FR-RPT-05 and puzzle themes. | P-01, P-03 |
| FR-REV-22 | Opening a game shall first show a recap in front of its review: the result, the accuracy and the estimated rating of both players, and how many moves of each kind they played. One action goes on to the review. | S | 1 | T | A button, Enter and Escape lead to the review; while the engine works, the recap shows the progress, fills in and never makes the player wait; a rating is called an estimate, and none is shown where `docs/spec/scoring.md` gives none; coming back to an open review doesn’t show it again; nothing in it flashes (NFR-SAFE-04). | P-01, FR-REV-03, FR-REV-04 |
| FR-REV-23 | At a move that could have been better, a button of the review shall play the engine’s best move on the board instead, and lead back to the game. | S | 1 | T | The button and a key put the best move on the board, with its seal and its line; the same button leads back to the move of the game; it can’t be pressed where the game’s move was the best. | P-01, FR-REV-02, FR-REV-09 |
| FR-REV-24 | After a move that was judged an Inaccuracy, Mistake, Miss or Blunder, the board shall show with arrows what the explanation says: the other side’s best answer, if that is what was wrong with the move, and the better move. The player may hide the arrows. | S | 1 | T | The answer’s arrow and a mark on each piece that it goes for match the explanation; a button and a key hide and show all arrows, and the choice is there after a restart. | P-01, FR-REV-07 |
| FR-REV-25 | The Review tab shall hold the game that was reviewed last, and History shall show the way back to it above the list of games. | S | 1 | T | The game stays at its move while the player looks at other tabs, and is there after a restart, without its recap; History names its players, result and date and leads to it with one press; before the first review, and after the game was deleted, Review says how to get one and History shows no way back. | P-01, FR-APP-11 |

### 4.4 RPT: player report

| ID | Requirement | Pri | Ph | Ver | Acceptance criteria | Trace |
| --- | --- | --- | --- | --- | --- | --- |
| FR-RPT-01 | The report shall unlock after 20 analysed games of the user and show progress toward that number before then. | M | 2 | T | With 19 games, the report shows “19 of 20”; at 20 it renders. | P-03 |
| FR-RPT-02 | The report shall compute sub-ratings for Openings, Tactics, Piece safety (blunders), Conversion, Defence, Endgames and Time use, each by a method published in the report spec (`docs/spec/report.md`, A-11). | M | 2 | T | Each sub-rating has a documented formula and a unit test on a fixed game set. | P-03 |
| FR-RPT-03 | Every number in the report shall link to the games and moves that produced it. | M | 2 | T | Clicking a sub-rating lists its contributing moves; the list is non-empty whenever the value is shown. | P-03 |
| FR-RPT-04 | The report shall rank the user’s top 3 recurring weaknesses by estimated points lost per 100 games, each with a one-line description and a matching training action. | M | 2 | T | On a synthetic profile with injected fork misses, “missed forks” ranks first and links to a fork drill. | P-03, P-04 |
| FR-RPT-05 | The report shall include a tactics collection: motifs found, missed and allowed, by motif type and piece. | M | 2 | T | Counts equal the motif table for the selected filter. | P-03 |
| FR-RPT-06 | The report shall show opening performance per opening and colour: games, score, average accuracy, average evaluation after move 15, and typical departure move. | M | 2 | T | Values match a reference SQL query on a fixture database. | P-03, P-13 |
| FR-RPT-07 | The report shall be filterable by time control, date range, colour, account and rated status. | M | 2 | T | Changing a filter updates every section within the budget of NFR-PERF-06. | P-03 |
| FR-RPT-08 | The report shall show monthly trends of rating, accuracy and each sub-rating. | M | 2 | T | Trend lines have one point per month with at least 3 games. | P-03 |
| FR-RPT-09 | The report shall show conversion (share of games reaching win% 80 or more that were won) and defence (share of games reaching win% 20 or less that were saved). | M | 2 | T | Values match the analysis crate on fixtures. | P-03, P-08 |
| FR-RPT-10 | When clock data exists, the report shall show time spent by game phase, how often the user enters time trouble, and their error rate in time trouble versus otherwise. | S | 2 | T | Values match fixtures with known clocks. | P-03, P-23 |
| FR-RPT-11 | A “this year” view shall summarise a calendar year: games, peak rating, most played openings, best game by accuracy, and most improved area. No personality cards or real people’s names. | C | 2 | T | View renders for any year with at least one game. | P-03 |
| FR-RPT-12 | The user may export the report as a printable PDF. | C | 3 | D | PDF prints on A4 and Letter without clipped content. | P-17 |
| FR-RPT-13 | The report shall be deterministic: the same games, analyses and versions always produce the same numbers. | M | 2 | T | Two runs on the same fixture produce byte-identical report data. | P-03 |

### 4.5 TOD: daily plan

| ID | Requirement | Pri | Ph | Ver | Acceptance criteria | Trace |
| --- | --- | --- | --- | --- | --- | --- |
| FR-TOD-01 | Today shall show a plan of 3 tasks (2 to 5 by setting) that fits the user’s daily time budget, chosen from report weaknesses, due cards and recent games. | M | 1 | T | For budgets of 15, 30 and 45 minutes, the sum of task estimates stays within ±20% of the budget. Phase 1 uses rules; phase 2 adds report weaknesses. | P-04 |
| FR-TOD-02 | Each task shall state in one line why it was chosen, citing the number behind it. | M | 1 | T | Every task template has a reason string with a bound metric; none renders without one. | P-04 |
| FR-TOD-03 | Before the report unlocks, the plan shall use puzzles at the user’s rating, a review of the latest game and any due cards. | M | 1 | T | A fresh profile with no games gets a puzzle-only plan; with one game, a review task appears. | P-04 |
| FR-TOD-04 | The plan shall be built once per local day (day starts 04:00 by default) and stay stable that day; the user may replace one task per day. | S | 1 | T | Reopening the app the same day shows the same plan; after 04:00 a new one appears. | P-04 |
| FR-TOD-05 | Today shall show progress per task and for the day, and record completion. | M | 1 | T | Completing a task marks it done and updates the day’s progress immediately. | P-04 |
| FR-TOD-06 | The app shall show a quiet count of days with the plan completed, with no loss messages, guilt prompts or reminders unless the user enables them. | S | 1 | I | UX copy review confirms no shaming text; no notification is sent by default. | P-04 |
| FR-TOD-07 | When new games arrive, Today shall show a “latest game” card with its result, accuracy and one key moment. | M | 1 | T | Importing a game updates the card within 5 s of its quick review finishing. | P-01, P-04 |
| FR-TOD-08 | Today may offer a daily puzzle chosen deterministically from the local pack by date, so it works offline. | C | 1 | T | Same date and pack give the same puzzle on every device. | P-05 |
| FR-TOD-09 | The user may enable one daily reminder at a chosen time; off by default. | C | 2 | D | Reminder fires at the set local time on desktop and phone. | P-04 |
| FR-TOD-10 | The planner shall adapt: tasks skipped 3 times in a row are shown less often, and weaknesses are re-ranked weekly from new games. | S | 2 | T | A simulated user who skips endgame tasks sees them less often, but at least weekly while the weakness stays in the top 3. | P-04 |

### 4.6 TAC: tactics

| ID | Requirement | Pri | Ph | Ver | Acceptance criteria | Trace |
| --- | --- | --- | --- | --- | --- | --- |
| FR-TAC-01 | The app shall serve rated puzzles from the local pack, chosen near the user’s puzzle rating and optionally by theme. | M | 1 | T | Selection meets NFR-PERF-04; served puzzles fall within ±150 of the user’s rating unless the theme pool is too small. | P-05 |
| FR-TAC-02 | Puzzle rating shall use Glicko-2, with a rating history chart. | M | 1 | T | Rating updates match a reference Glicko-2 implementation on recorded sequences. | P-05 |
| FR-TAC-03 | The user may choose themes (Lichess theme taxonomy, for example fork, pin, mate in 2, rook endgame) and see performance per theme. | M | 1 | T | Theme stats equal attempts filtered by theme. | P-05 |
| FR-TAC-04 | In a puzzle the opponent’s last move shall be animated first; a wrong move shall be shown as wrong with Retry and Show solution; a hint shall count the attempt as failed. | M | 1 | T | E2E test solves, fails and uses hint; rating changes match each outcome. | P-05 |
| FR-TAC-05 | The app shall generate puzzles from the user’s own games at moves labelled Mistake or Blunder where the best move is clearly unique (win% gap of 15 or more to the second-best). | M | 1 | T | Generated puzzles have one solution per step on a validation set; ambiguous positions are rejected. | P-06 |
| FR-TAC-06 | Own-mistake puzzles shall be scheduled with FSRS spaced repetition. | M | 2 | T | Card intervals match the FSRS reference implementation for recorded answers. | P-06 |
| FR-TAC-07 | A rush mode shall offer 3-minute, 5-minute and survival runs with rising difficulty, 3 strikes, and personal bests. | S | 1 | T | A run ends at time-out or third miss; the best score is stored per mode. | P-05 |
| FR-TAC-08 | Woodpecker mode shall build a fixed set (100 to 1,000 puzzles, chosen band and themes) and track each cycle’s time and accuracy, with a goal of finishing each cycle faster. | M | 2 | T | Cycle 2 replays the same set in new order; the cycle summary compares time and accuracy with cycle 1. | P-10 |
| FR-TAC-09 | A starter pack of about 300,000 puzzles shall be the default; the full Lichess set shall be an optional download. | M | 1 | T | The starter pack covers every theme and rating band of 100 points from 600 to 2800 with at least 200 puzzles each, or all that the Lichess database has where it has fewer. | P-05, P-20 |
| FR-TAC-10 | After any puzzle, the user may open it in Analyze or open its source game (own game, or the Lichess game when online). | S | 1 | T | “Analyze” opens the puzzle position with the solution as a variation. | P-05, P-09 |
| FR-TAC-11 | The user may play puzzles blindfold: pieces disappear after a chosen number of seconds. | C | 2 | T | Pieces hide after the delay; moves can be entered by keyboard. | P-12 |
| FR-TAC-12 | Every puzzle and drill attempt shall be stored with date, duration, result, mode and rating change, with statistics per theme. | M | 1 | T | Each attempt in every mode creates exactly one record; attempts are included in the export (FR-DAT-05). | P-05, P-10 |

### 4.7 OPN: openings

| ID | Requirement | Pri | Ph | Ver | Acceptance criteria | Trace |
| --- | --- | --- | --- | --- | --- | --- |
| FR-OPN-01 | The user may create a repertoire per colour by playing moves on the board, importing PGN, or generating it from the moves they actually play in their games. | M | 2 | T | “From my games” builds a tree of the user’s moves with at least 3 occurrences. | P-07 |
| FR-OPN-02 | The repertoire shall show as a tree with comments and, at each opponent node, how often each reply is played (from bundled Lichess statistics or the user’s games). | M | 2 | T | Reply frequencies match the source data for fixture positions. | P-07 |
| FR-OPN-03 | In a drill the app plays opponent moves weighted by popularity and the user must answer with their repertoire move; each line is an FSRS card. | M | 2 | T | Due lines are drilled first; a correct answer lengthens the interval per FSRS. | P-07 |
| FR-OPN-04 | On a wrong move in a drill, the app shall show the repertoire move and its comment, and repeat the line later in the same session. | M | 2 | T | A missed line reappears before the session ends. | P-07 |
| FR-OPN-05 | The app shall flag gaps: opponent replies played in at least 5% of games at a node with no prepared answer. | S | 2 | T | Fixture repertoire with a known gap shows exactly that gap. | P-07 |
| FR-OPN-06 | After a review, the app shall show where the game left the user’s repertoire and offer to add the played line or drill the right one. | S | 2 | T | A game that deviates at move 7 shows a “Left repertoire at 7...Nf6” notice with both actions. | P-07, P-01 |
| FR-OPN-07 | The app may include a small set of original starter repertoires, checked by the chess content reviewer. | C | 2 | I | Each starter line has reviewer sign-off recorded in the repo. | P-07 |
| FR-OPN-08 | The user may export a repertoire as PGN. | M | 2 | T | Export and re-import produce the same tree. | P-07, P-20 |
| FR-OPN-09 | The user may show an engine evaluation at any repertoire node, cached after first use. | S | 2 | T | A second request for the same node returns from cache in under 50 ms. | P-07 |
| FR-OPN-10 | An opening session shall show the due count, drill due cards first, then new cards up to a daily limit (default 10, settable 0 to 100). | M | 2 | T | A session can stop at any time and keep its progress; due opening cards feed the daily plan. | P-07, P-04 |

### 4.8 END: endgames

| ID | Requirement | Pri | Ph | Ver | Acceptance criteria | Trace |
| --- | --- | --- | --- | --- | --- | --- |
| FR-END-01 | The app shall provide theory drills for essential endgames, including king and pawn opposition, Lucena, Philidor, queen against rook, and bishop and knight mate. | M | 2 | T | Each drill starts from a set of verified positions and has a stated goal. | P-11 |
| FR-END-02 | In an endgame drill the user plays against tablebase-perfect defence and succeeds by reaching the theoretical result within twice the optimal number of moves. | M | 2 | T | Optimal play passes; a line that throws the win fails with the move where it went wrong. | P-11 |
| FR-END-03 | Syzygy 3 to 5 piece tablebases shall be an optional download; 6 and 7 piece positions shall use the Lichess tablebase API when online and show a clear offline notice otherwise. | M | 2 | T | Offline with no local table, the drill explains what is missing instead of failing. | P-11, P-20 |
| FR-END-04 | The app shall turn positions from the user’s games with 7 or fewer pieces, where the result changed (won to drawn, drawn to lost), into endgame drills. | S | 2 | T | Fixture game with a thrown rook endgame yields that drill. | P-11, P-06 |
| FR-END-05 | Analyze shall show win, draw or loss and distance to zeroing for every legal move when the position is in a tablebase. | M | 2 | T | Values match the tablebase for fixture positions. | P-11, P-09 |

### 4.9 PLY: play against human-like bots

| ID | Requirement | Pri | Ph | Ver | Acceptance criteria | Trace |
| --- | --- | --- | --- | --- | --- | --- |
| FR-PLY-01 | The user may play a bot that imitates human players at a chosen rating, at minimum from 1100 to 1900 in steps of 100, using the Maia-2 model. | M | 2 | A | Top-1 move agreement with held-out human games at each rating is within 3 points of the published Maia-2 figures. | P-08 |
| FR-PLY-02 | Bots shall have original personas with a rating, an opening repertoire, a playing style and a time-use profile; no real people’s names. | S | 2 | I | Persona file lists each field; content review confirms originality. | P-08 |
| FR-PLY-03 | Games may be untimed or timed (with increment), with a clock shown for both sides. | M | 2 | T | Flag fall ends a timed game with the correct result. | P-08 |
| FR-PLY-04 | “Win this position” shall start a bot game from a position in the user’s own games where they reached win% 80 or more and did not win. | M | 2 | T | Positions offered come only from such games; a win is recorded against that weakness. | P-08, P-03 |
| FR-PLY-05 | The user may turn on a blunder check that warns before a move that loses at least the Blunder threshold in win% (engine search of at most 300 ms per move), off by default and recorded separately. | S | 2 | T | On fixtures, the warning appears for hanging moves and not for sound sacrifices that the engine rates as best. | P-08 |
| FR-PLY-06 | Takebacks shall be configurable; every finished bot game shall be saved and reviewed automatically, and left out of the report by default (A-13, Q-22). | M | 2 | T | A finished game appears in History with a quick review. | P-08, P-01 |
| FR-PLY-07 | An interrupted bot game shall resume where it stopped after restart. | S | 2 | T | Quit mid-game, restart: same position, clocks paused. | P-08 |
| FR-PLY-08 | The user may start a bot game from any position in Analyze. | S | 2 | T | “Play from here” opens Play with that FEN. | P-08, P-09 |

### 4.10 VIS: vision drills

| ID | Requirement | Pri | Ph | Ver | Acceptance criteria | Trace |
| --- | --- | --- | --- | --- | --- | --- |
| FR-VIS-01 | A coordinates drill shall ask the user to find or name squares against the clock, from either side of the board. | S | 2 | T | Score and average response time are stored per session and per side. | P-12 |
| FR-VIS-02 | A blindfold drill shall replay a line with pieces hidden and ask questions (where a piece is, whether a square is attacked) or ask for the next move in SAN. | S | 2 | T | Answers are checked against the position; results are stored. | P-12 |
| FR-VIS-03 | Blindfold difficulty shall rise with the number of moves played unseen, from 2 to 20. | C | 2 | T | Passing a level unlocks the next length. | P-12 |

### 4.11 ANA: analysis board

| ID | Requirement | Pri | Ph | Ver | Acceptance criteria | Trace |
| --- | --- | --- | --- | --- | --- | --- |
| FR-ANA-01 | The analysis board shall run the engine on the current position with 1 to 5 lines, showing evaluation, depth, speed and an evaluation bar, until stopped or until the time for a position is up: 30 seconds by default, or what the user chooses, no limit included. | M | 1 | T | Changing the position restarts analysis within 100 ms; stop halts the engine within 200 ms; a new profile stops after 30 seconds, and “Think longer” goes on. | P-09 |
| FR-ANA-02 | The user may set up any position with an editor or by pasting FEN, including side to move, castling rights and en passant, with a legality check. | M | 1 | T | Illegal positions (for example two white kings) are refused with the reason. | P-09 |
| FR-ANA-03 | The board shall keep a move tree with variations that can be promoted, deleted and commented. | M | 1 | T | Tree operations round-trip through PGN export. | P-09, P-18 |
| FR-ANA-04 | The user may load a position or game from PGN, FEN or the clipboard. | M | 1 | T | Pasting a FEN or PGN anywhere in Analyze loads it. | P-09 |
| FR-ANA-05 | An explorer panel shall show the moves played from the current position in the user’s games, with results; online sources are optional and off by default. | S | 2 | T | Counts match the database for fixture positions. | P-13 |
| FR-ANA-06 | The engine’s lines may be shown as arrows on the board, with a threat mode for the side not to move. | S | 1 | T | Arrows match the top lines; threat mode shows the opponent’s best move. | P-09 |
| FR-ANA-07 | On desktop, the user may add their own UCI engines, set their options and choose one per analysis; a new engine binary needs explicit confirmation before its first run. | S | 2 | T | A test engine is added and runs; an unconfirmed binary is never started. Not on iOS. | P-09 |
| FR-ANA-08 | The user may save an analysis as a game in the database. | S | 1 | T | Saved game appears in the games list with its tree. | P-09, P-13 |
| FR-ANA-09 | Moves may be entered by drag, by click-click, or by typing SAN or UCI with autocomplete. | M | 1 | T | Typing “Nf3” plays the move; ambiguous input lists the options. Board-wide rules are in FR-APP-16 and FR-ACC-01. | P-09, P-19 |

### 4.12 DB: personal games database and explorer

| ID | Requirement | Pri | Ph | Ver | Acceptance criteria | Trace |
| --- | --- | --- | --- | --- | --- | --- |
| FR-DB-01 | The games list shall show date, opponent, ratings, result, opening, time control, accuracy and source, with sorting and filtering, and scroll smoothly at 50,000 games. | M | 1 | T | Scrolling 50,000 rows holds the frame budget in NFR-PERF-03. | P-13 |
| FR-DB-02 | The user may search games that reached a position (exact match). | M | 2 | T | Search over 50,000 games meets NFR-PERF-05. | P-13 |
| FR-DB-03 | The user may search by player, opening, result, date, time control, accuracy range and presence of a label (for example games with a blunder). | M | 2 | T | Each filter matches a reference SQL query on a fixture database. | P-13 |
| FR-DB-04 | A personal opening explorer shall show the tree of moves from the user’s games with game counts and score per move, split by colour. | M | 2 | T | Counts match the positions table for fixture data. | P-13 |
| FR-DB-05 | The user may tag games and group them into collections. | C | 2 | T | Tags filter the list and survive export to PGN as a header. | P-13 |
| FR-DB-06 | The user may delete games or exclude them from statistics without deleting. | M | 1 | T | An excluded game is absent from the report but still opens. | P-13, P-03 |

### 4.13 DAT: data packs, backup, export and privacy controls

| ID | Requirement | Pri | Ph | Ver | Acceptance criteria | Trace |
| --- | --- | --- | --- | --- | --- | --- |
| FR-DAT-01 | Data packs shall download on first need, show their size beforehand, verify a SHA-256 hash, resume after interruption, and install atomically. | M | 1 | T | A corrupted download is rejected and retried; a half-downloaded pack never loads. | P-20 |
| FR-DAT-02 | Settings shall list installed packs with size and version, and let the user update or delete each. | M | 1 | T | Deleting a pack frees its disk space and features that need it show an empty state with “Download”. | P-20 |
| FR-DAT-03 | The user may back up all data in one action; on desktop, automatic daily backups shall keep the last 7. | M | 1 | T | Backup taken during an active analysis restores to a consistent database. | P-20 |
| FR-DAT-04 | The user may restore from a backup file after a preview of its date, game count and app version. | M | 1 | T | Restoring a backup from an older app version migrates it; a newer one is refused with a message. | P-20 |
| FR-DAT-05 | The user may export games as PGN, statistics as CSV and all data as JSON at any time. | M | 1 | T | JSON export validates against a published schema; PGN export re-imports losslessly. | P-20 |
| FR-DAT-06 | The user may delete all local data, which removes the database, backups (on request), packs and keychain entries. | M | 1 | T | After reset, the app starts as on first run and no user files remain in the app-data folder. | P-20 |
| FR-DAT-07 | Before any schema migration, the app shall back up the database automatically and roll back if the migration fails. | M | 1 | T | A forced migration failure leaves the original database untouched and the app usable on its previous version data. | P-20 |
| FR-DAT-08 | A Network page in Settings shall list every host the app can contact and why, and an Offline switch shall block all network use. | S | 1 | T | With Offline on, a test proxy records zero connections across a full E2E run. | P-20 |
| FR-DAT-09 | All of a profile’s data shall live in one SQLite file in the OS app-data folder, whose path and size Settings shows, with a button to open its folder. | M | 1 | T | User data is stored nowhere else except keychain secrets, the settings mirror, data packs, logs and backups (inspection of the store crate). | P-20 |

### 4.14 SYN: optional sign-in and sync between devices

| ID | Requirement | Pri | Ph | Ver | Acceptance criteria | Trace |
| --- | --- | --- | --- | --- | --- | --- |
| FR-SYN-01 | Devices shall sync once the user has signed in on each of them (FR-SYN-09) and has confirmed the new device on one that syncs already, by scanning a QR code or typing a short code. | M | 4 | D | Desktop and phone, both signed in, are confirmed and syncing in under 1 minute; a device that was not confirmed gets no data. | P-21 |
| FR-SYN-02 | Sync shall carry games, analyses, attempts, cards, repertoires, plans and shared settings; data packs and device-only settings are not synced. | M | 4 | T | After sync, both devices’ exported JSON (minus device-only fields) is identical. | P-21 |
| FR-SYN-03 | Changes made offline on several devices shall merge deterministically into the same state, with no conflict dialogs. | M | 4 | T | Property test: random edit sequences on 3 simulated devices converge to identical state in any merge order. | P-21 |
| FR-SYN-04 | A device on an older sync protocol shall be asked to update and shall not merge. | M | 4 | T | Version mismatch stops sync with an “Update to sync” message; no data changes. | P-21 |
| FR-SYN-05 | Settings shall show paired devices, last sync time and pending changes, and let the user unpair a device, revoking its key. | M | 4 | T | An unpaired device can no longer connect. | P-21 |
| FR-SYN-06 | The app shall say when sync uses a public relay, and let the user turn relays off or set their own relay. | S | 4 | T | With relays off, sync works only on direct paths and says so. | P-21 |
| FR-SYN-07 | A phone may hand deep analysis to a paired desktop; results return by sync. | S | 4 | D | A game queued on the phone is analysed on the desktop and appears analysed on the phone. | P-21, P-14 |
| FR-SYN-08 | Without signing in, the user may move data through a sync file (for example in a cloud drive folder) that merges like a live sync. | S | 4 | T | Export bundle on device A, import on device B: same result as live sync. | P-21 |
| FR-SYN-09 | The user may sign in with Google or with Apple. Signing in shall be optional, and only sync and using a purchase on another device shall need it. | M | 4 | T | Without signing in, every other feature works, a subscription works on the phone it was bought on, and no screen asks for a sign-in before the user starts one of the two. | P-21, P-22 |
| FR-SYN-10 | A signed-in user shall be able to sign out and to delete their account inside the app. | M | 4 | T | Deleting asks first, removes everything the account holds on a server, and leaves the games and progress on the device unchanged. | P-21 |

### 4.15 LIC: purchase, licence and updates

| ID | Requirement | Pri | Ph | Ver | Acceptance criteria | Trace |
| --- | --- | --- | --- | --- | --- | --- |
| FR-LIC-01 | On desktop, the user may enter a licence key bought through the merchant of record; it is checked once online and then stored. Behaviour without a key follows the answer to question Q-1. | M | 4 | T | A valid key activates; an invalid key shows why; a revoked key is handled per Q-1. | P-22 |
| FR-LIC-02 | Once activated, the licence shall never require the network again on that device. | M | 4 | T | Activated app runs offline for 365 simulated days without a prompt. | P-22 |
| FR-LIC-03 | On phones, the app shall be free, and training shall need a subscription that is bought in the app through the store. | M | 4 | D | Without a subscription, import, review and analysis work; a purchase in TestFlight and in the Play test track opens training; training closes when the subscription ends, and no progress is lost. | P-22 |
| FR-LIC-04 | On phones, the user may restore a subscription on a new device. | M | 4 | D | Restore works after reinstall on both stores. | P-22 |
| FR-LIC-05 | The desktop app shall download updates in the background, verify their signature, install on restart, and show what is new; stable and beta channels are offered. | M | 1 | T | A tampered update is rejected; switching to beta receives the next beta build. | P-19 |
| FR-LIC-06 | The user may postpone or turn off automatic updates; no update is forced, except that sync needs matching protocols (FR-SYN-04). | M | 1 | T | With updates off, the app never downloads an update. | P-19 |
| FR-LIC-07 | Builds from source shall have no licence check, as the GPL allows. | M | 4 | I | The check is behind a build flag off by default; CI builds both variants. | P-22 |

### 4.16 COA: coach and phase 3 extras

| ID | Requirement | Pri | Ph | Ver | Acceptance criteria | Trace |
| --- | --- | --- | --- | --- | --- | --- |
| FR-COA-01 | An optional coach chat shall answer questions about the user’s games by calling the engine, motif detector and database, and every claim shall cite a game and move. | C | 3 | T | On an evaluation set of 100 questions, no answer contains an uncited chess claim. | P-15 |
| FR-COA-02 | The coach shall run either a local model (size chosen by a hardware check) or a model reached with the user’s own API key, stored in the keychain; off by default, with the data sent shown before first use. | C | 3 | T | With the coach off, no model is downloaded and no request is made. | P-15 |
| FR-COA-03 | The coach shall refuse to state chess facts the tools did not return, and deterministic explanations (FR-REV-07) stay available without it. | C | 3 | T | Adversarial prompts in the evaluation set produce refusals, not invented lines. | P-15 |
| FR-COA-04 | A “guess the move” mode shall replay public-domain master games and score each guess against the engine. | C | 3 | T | Scores match engine win% loss per guess. | P-16 |
| FR-COA-05 | A time-trouble drill shall replay positions where the user erred under time pressure, with a short clock. | C | 3 | T | Positions come only from moves flagged by FR-REV-14. | P-23 |

### 4.17 ACC: accessibility of the board

These turn the WCAG 2.2 AA target (NFR-A11Y) into testable features of the chess board, which a generic UI kit does not cover.

| ID | Requirement | Pri | Ph | Ver | Acceptance criteria | Trace |
| --- | --- | --- | --- | --- | --- | --- |
| FR-ACC-01 | Every board shall accept moves typed as SAN or UCI in a move box next to it. | M | 1 | T | “Nf3”, “g1f3”, “O-O” and “e8=Q” are accepted; ambiguous or illegal input is refused with the reason in text, and the board does not change. | P-19, NFR-A11Y |
| FR-ACC-02 | The board shall be fully usable by keyboard: arrows move a focus square, Enter or Space picks up and drops, Escape cancels. | M | 1 | T | A full game can be played and reviewed without a pointer; focus is always visible (3:1 against both square colours). | P-19, NFR-A11Y |
| FR-ACC-03 | Moves, checks, results and review labels shall be announced to screen readers in words. | M | 1 | D | With NVDA, VoiceOver and Orca, a move is read as “Knight to f3, check” and a reviewed move as “Mistake, best was Bishop takes e5”; announcements never repeat or queue up during fast navigation. | P-19, NFR-A11Y |
| FR-ACC-04 | A command shall describe the current position in words, by piece or by rank. | S | 1 | D | The description lists every piece once, white first, and matches the FEN on 20 test positions. | P-19 |
| FR-ACC-05 | No information shall be carried by colour alone: labels, highlights, arrows and chart series also differ by glyph, shape, pattern or text. | M | 1 | I | A greyscale screenshot review of every screen in UF-01 to UF-05 loses no meaning. | NFR-A11Y, UI-03 |
| FR-ACC-06 | The app shall follow the OS reduced-motion and text-size settings. | M | 1 | T | With reduced motion on, durations are 0 except the last-move highlight (FR-UI-07); at 200% text size no text is cut off or overlaps on the reference window sizes; rail and bottom bar labels stop growing at 1.3 times and show large on a long press. | NFR-A11Y, UI-07 |

### 4.18 UI: visual and interaction rules from the art direction

These bind the recommended Scoresheet art direction (https://claude.ai/artifact/YRbPf4R5CtASpJUF49vkWJ) where it affects behaviour or can be tested. Values marked with a decision number change if Mush decides otherwise in the art direction review.

| ID | Requirement | Pri | Ph | Ver | Acceptance criteria | Trace |
| --- | --- | --- | --- | --- | --- | --- |
| FR-UI-01 | The board shall offer the themes Tournament (default), Maple, Lagoon, Heather, Stone and High contrast, with flat squares. | S | 1 | T | Light and dark squares are 2.3:1 to 3.2:1 apart in WCAG contrast (High contrast 4.5:1 or more), with OKLCH chroma at most 0.11; coordinates reach 3:1 on both squares, plain or highlighted (4.5:1 in the high-contrast appearance); in High contrast every highlighted square also carries a 3 px ink ring at 3:1 or more against both squares. | Art direction decision 7, P-19 |
| FR-UI-02 | Nothing shall cover the board during play or drills: no toast, banner, dialog or popover over its squares. The one exception is the promotion chooser, which lies on the promotion file and covers at most four squares. | M | 1 | T | Screenshot tests of every board screen with notifications triggered show the board’s 64 squares unobstructed; with the promotion chooser open, at most four squares of the promotion file are covered; messages go to the side panel or status line. | Art direction, FR-APP-14 |
| FR-UI-03 | A review shall show the kind of every move as a seal of wax on the board, in the move list and in the counts: !!, !, ?!, ? and ?? for Brilliant, Great, Inaccuracy, Mistake and Blunder, a crown for Best, a star for Excellent, a tick for Good, an open book for Book and a cross for Miss. Marks that a PGN brings keep the classical signs. | S | 1 | I | The kinds match `docs/spec/scoring.md`; no move that is reviewed is without a seal; each seal has an accessible name (FR-ACC-03) and differs from the others by its sign, not only by its colour (FR-ACC-05). | Art direction decision 5, FR-REV |
| FR-UI-04 | Figurine notation shall use Chesson’s own piece silhouettes, never Unicode chess symbols. | S | 1 | I | No U+2654 to U+265F character appears in the rendered UI; the figurines follow the chosen piece set. | Art direction |
| FR-UI-05 | Pieces shall default to Chesson Regular, Chesson’s own set, in three palettes (Ivory and walnut by default, Pearl and graphite, Cream and burgundy), with baked depth layers, a cast shadow tinted by the square under the piece, a lifted pose for dragging and two optical sizes; no CSS filter or box-shadow is applied to piece elements. cburnett stays as an alternative set. | S | 1 | T | The board animates at 60 fps on the reference machines (NFR-PERF-03) with the default set; every palette ships all twelve pieces; the cast shadow takes the board’s light-square tint on light squares and its dark-square tint on dark squares; a test fails on filter or box-shadow in piece styles. | Art direction decisions 3 and 7 |
| FR-UI-06 | The UI shall use Google Sans Flex with rounded ends, with Source Serif 4 for commentary and coach text, and tabular figures wherever numbers update. | S | 1 | I | Only these two families are bundled; evaluations, clocks and ratings do not shift width as they change. | Art direction decision 2 |
| FR-UI-07 | Motion shall use fixed durations: piece move 150 ms, capture 100 ms, eval bar 300 ms, dialogs 200 ms; with reduced motion all are 0 but the last-move highlight stays. | M | 1 | T | Durations come from tokens only (lint); a reduced-motion test checks every animation is instant. | Art direction, FR-ACC-06 |
| FR-UI-08 | The app shall play only move, capture, check and low-time sounds, each switchable and off-able as a group. | S | 1 | D | Beta sounds are CC0; commissioned sounds replace them before 1.0 (tracked as an issue). | Art direction |
| FR-UI-09 | Light and dark appearance shall follow the system by default, with a manual override. | M | 1 | T | Changing the OS theme while the app runs switches it within 1 s without restart. | Art direction |
| FR-UI-10 | Exported board images and printed diagrams shall use the Diagram theme regardless of the screen theme; Diagram is not offered as a screen theme. | C | 2 | T | An export from each screen theme gives the same image bytes for the same position; the board theme setting does not list Diagram. | Art direction, FR-DAT |
| FR-UI-11 | The app icon shall show the Chesson Regular knight in the brand colours, without letters, and follow each system’s icon format. | M | 1 | I | On macOS and iOS the icon is a layered Icon Composer file with default, dark and tinted looks, and the system rounds its corners; a CI check fails when the built Mac app lacks it; the icons for Windows, Linux, Android and macOS 13 to 15 come from the same drawing; Mush approves the drawing. | Apple guidelines check, Art direction |

## 5. Non-functional requirements

Every non-functional requirement has a number and a way to measure it. They are grouped by the nine ISO/IEC 25010:2023 product quality characteristics, with accessibility, privacy, localization and legal split out because Chesson makes specific promises about them. Unless stated, timings are the 95th percentile on the reference machine (assumption A-1); “floor machine” means the minimum hardware.

| Code | ISO/IEC 25010:2023 characteristic | Count |
| --- | --- | --- |
| FUNC | Functional suitability (correctness) | 6 |
| PERF | Performance efficiency | 12 |
| COMP | Compatibility | 4 |
| USE | Interaction capability (formerly usability) | 9 |
| A11Y | Interaction capability: accessibility | 6 |
| REL | Reliability | 8 |
| SEC | Security | 8 |
| PRIV | Security: privacy | 4 |
| MNT | Maintainability | 7 |
| FLEX | Flexibility (formerly portability) | 5 |
| SAFE | Safety | 4 |
| I18N | Flexibility: localization | 4 |
| LEG | Legal and licence compliance (outside ISO 25010) | 5 |

### 5.1 FUNC: functional correctness

| ID | Requirement | Target and how measured | Pri | Ph | Ver |
| --- | --- | --- | --- | --- | --- |
| NFR-FUNC-01 | Move generation shall be correct for standard chess and Chess960. | 100% of standard perft suites to depth 6 pass in CI. | M | 0 | T |
| NFR-FUNC-02 | Move labels shall agree with expert judgement. | On a labelled benchmark of at least 300 games: 75% or more exact agreement, 95% or more within one label step; CI fails if agreement drops by more than 1 point. | M | 1 | A |
| NFR-FUNC-03 | PGN import and export shall be lossless. | 1,000,000 games from the Lichess database round-trip with identical movetext, headers and comments. | M | 1 | T |
| NFR-FUNC-04 | Analysis shall be reproducible. | With a fixed node count and one thread, two runs produce identical output (snapshot tests). | M | 1 | T |
| NFR-FUNC-05 | Explanations shall be correct. | Zero explanations contradict the engine on the benchmark; the content reviewer judges at least 95% of a 200-item sample correct and clear before each phase gate. | M | 1 | A |
| NFR-FUNC-06 | Rating and scheduling maths shall match reference implementations. | Glicko-2 outputs equal reference values within 1e-6 on recorded sequences; FSRS outputs do too from phase 2, when the first cards are scheduled (FR-TAC-06). | M | 1 | T |

### 5.2 PERF: performance efficiency

| ID | Requirement | Target and how measured | Pri | Ph | Ver |
| --- | --- | --- | --- | --- | --- |
| NFR-PERF-01 | Cold start to a usable board. | Under 1 s on the reference machine, under 2 s on the floor machine; timed before each release. | M | 1 | A |
| NFR-PERF-02 | Quick review of a 40-move game. | Under 4 s on 8 cores, under 10 s on 4 cores; regression tracked by instruction-count benchmarks in CI. | M | 1 | A |
| NFR-PERF-03 | Smooth board and lists. | 60 fps minimum (99th percentile frame under 16.7 ms) for drag, animation and scrolling a 50,000-row list; 120 fps on high-refresh screens where the webview allows. | M | 1 | A |
| NFR-PERF-04 | Puzzle selection by rating and theme. | Under 20 ms. | M | 1 | T |
| NFR-PERF-05 | Position search over 50,000 games. | Under 200 ms. | M | 2 | T |
| NFR-PERF-06 | Report computation. | Filter change re-renders in under 500 ms; full rebuild under 5 s, both for 5,000 analysed games. | M | 2 | T |
| NFR-PERF-07 | Memory. | Under 200 MB idle without engines; under 500 MB peak while importing a 100,000-game PGN. | M | 1 | A |
| NFR-PERF-08 | Download size. | The desktop installer includes Stockfish and no data packs; each installer is at most 100 MB, and the Linux AppImage, which carries its own web view, at most 180 MB; phone download under 80 MB. | S | 1 | I |
| NFR-PERF-09 | Input latency. | Move drop to board update under 50 ms; visible feedback for any action under 100 ms. | M | 1 | A |
| NFR-PERF-10 | Engine control. | Analysis starts within 100 ms of a position change and stops within 200 ms; app idle CPU under 1% with no jobs. | M | 1 | T |
| NFR-PERF-11 | Battery on phones and laptops. | On battery, analysis defaults to 2 threads with a time cap and pauses below 20% charge unless the user overrides. | S | 4 | T |
| NFR-PERF-12 | Import throughput. | Local PGN parsed and stored at 2,000 games per second or more on the reference machine. | S | 1 | A |

### 5.3 COMP: compatibility

| ID | Requirement | Target and how measured | Pri | Ph | Ver |
| --- | --- | --- | --- | --- | --- |
| NFR-COMP-01 | Engine processes shall never outlive the app. | Zero orphan engine processes after 1,000 forced kills in the soak test. | M | 1 | T |
| NFR-COMP-02 | PGN shall follow the PGN standard and common extensions (`%clk`, `%eval`, `%csl`, `%cal`, NAGs). | Sample exports from Lichess, Chess.com, ChessBase and SCID import without loss. | M | 1 | T |
| NFR-COMP-03 | Any UCI-compliant engine shall work. | Stockfish, Lc0 and a fake test engine pass the engine contract tests. | S | 2 | T |
| NFR-COMP-04 | Breakage of the Chess.com or Lichess APIs shall be detected quickly. | Nightly contract tests against the live APIs open an issue within 24 hours of a change. | S | 1 | T |

### 5.4 USE: interaction capability

| ID | Requirement | Target and how measured | Pri | Ph | Ver |
| --- | --- | --- | --- | --- | --- |
| NFR-USE-01 | Time to first value. | A new user with an online account sees their first reviewed game within 2 minutes of first launch (median of 5 testers). | M | 1 | D |
| NFR-USE-02 | Learnability. | In moderated tests, 5 of 5 testers complete UF-01 to UF-05 without help; System Usability Scale 80 or higher. | M | 1 | D |
| NFR-USE-03 | Visual consistency. | All spacing, type, colour and radius values come from tokens; lint reports zero arbitrary values. | M | 1 | T |
| NFR-USE-04 | Error messages. | Every user-visible error says what happened and what to do next, with technical detail behind “Details”; each is reviewed with the ux-copy skill. | M | 1 | I |
| NFR-USE-05 | Low overwhelm. | One primary action per screen; at most 3 type sizes per screen, not counting the app's frame (navigation labels, board coordinates and the wordmark); at most 7 items per menu level. | M | 1 | I |
| NFR-USE-06 | Layouts. | Desktop from 960 × 640 px; phones from 360 × 640 px in portrait, and turned sideways with the short-window layout (board beside a panel of at least 240 px); tablets in both orientations, with no separate tablet layout: the window rules decide. | M | 1 | T |
| NFR-USE-07 | Long operations. | Anything over 1 s shows progress; anything over 10 s runs in the background and can be cancelled. | M | 1 | T |
| NFR-USE-08 | In-app help. | Each screen links to its help page; the scoring method is explained in-app in plain words. | S | 1 | I |
| NFR-USE-09 | No generic look. | Each screen passes the art direction’s anti-generic checklist (no streak flames, emoji badges, confetti, stock component styling, gradients on data, or colour beyond the 70/26/4 budget) in design review before merge. | S | 1 | I |

### 5.5 A11Y: accessibility

| ID | Requirement | Target and how measured | Pri | Ph | Ver |
| --- | --- | --- | --- | --- | --- |
| NFR-A11Y-01 | WCAG 2.2 AA conformance. | Zero serious or critical axe findings in CI; manual audit before each phase gate. | M | 1 | T |
| NFR-A11Y-02 | Full keyboard operation. | Every flow, including playing and drilling moves, completes by keyboard alone; no keyboard traps; focus ring at least 2 px with 3:1 contrast. | M | 1 | T |
| NFR-A11Y-03 | Screen readers. | Moves, evaluations and puzzle results are announced; tested with NVDA, VoiceOver (macOS and iOS), Orca and TalkBack before each gate. | M | 1 | D |
| NFR-A11Y-04 | Colour independence. | Labels and evaluation colours stay distinguishable under protanopia, deuteranopia and tritanopia simulation, and always come with an icon or text. | M | 1 | T |
| NFR-A11Y-05 | Motion and text size. | Reduced-motion setting turns off animation; text scales to 200% without loss of content; rail and bottom bar labels stop at 1.3 times and show large on a long press. | M | 1 | T |
| NFR-A11Y-06 | Target size. | Interactive targets at least 48 × 48 CSS px (pt on iOS, dp on Android), 8 px apart, on phones, tablets and whenever the main pointer is a finger; at least 28 × 28 CSS px with a mouse or trackpad. | M | 1 | T |

### 5.6 REL: reliability

| ID | Requirement | Target and how measured | Pri | Ph | Ver |
| --- | --- | --- | --- | --- | --- |
| NFR-REL-01 | Stability. | At most 1 crash per 200 hours of beta use, counted from crash files that testers choose to submit. | M | 1 | A |
| NFR-REL-02 | Engine crash isolation. | An engine crash never crashes the app; the job retries once, then shows as failed with the reason. | M | 1 | T |
| NFR-REL-03 | Data durability. | Zero database corruption across 1,000 forced kills during writes (soak test). | M | 1 | T |
| NFR-REL-04 | Safe upgrades. | Migration tests from every released schema version pass in CI. | M | 1 | T |
| NFR-REL-05 | Works offline. | With the network off, everything works except import, pack downloads, updates, online tablebase look-ups, signing in, sync and a remote coach; the E2E suite runs offline. | M | 1 | T |
| NFR-REL-06 | Resumable work. | Every background job resumes after restart without redoing finished work. | M | 1 | T |
| NFR-REL-07 | Hostile input. | PGN, FEN, UCI and sync parsers survive 24 CPU-hours of fuzzing per release with zero panics. | M | 1 | T |
| NFR-REL-08 | Recovery. | At startup an integrity check runs; if it fails, the app offers to restore the latest backup instead of crashing. | M | 1 | T |

### 5.7 SEC and PRIV: security and privacy

| ID | Requirement | Target and how measured | Pri | Ph | Ver |
| --- | --- | --- | --- | --- | --- |
| NFR-SEC-01 | Least privilege in the shell. | Tauri capabilities grant each window only the commands it uses; strict CSP; no remote code or remote pages in the webview. | M | 0 | I |
| NFR-SEC-02 | Network calls only from Rust, to an allow-list, over verified TLS (1.2 minimum, 1.3 preferred). | A test proxy sees only allow-listed hosts; certificate errors fail closed. | M | 1 | T |
| NFR-SEC-03 | Secrets only in the OS keychain. | Tokens and keys never appear in the database, logs, backups or exports (grep test). | M | 1 | T |
| NFR-SEC-04 | Signed software. | Windows Authenticode, macOS Developer ID with notarization, GPG-signed Linux packages and checksums, and signed updates; the update key has an offline backup. Exception, decided in Q-19: the first Windows beta is unsigned, with clear install notes, and Windows builds are signed before v1.0. | M | 1 | I |
| NFR-SEC-05 | Supply chain. | cargo-deny and pnpm audit pass; a CycloneDX SBOM ships with each release; dependency cooldown enforced; no known critical vulnerability at release. | M | 0 | T |
| NFR-SEC-06 | Downloaded and user-supplied code. | Data packs are hash- and signature-checked; user engines run only after confirmation with validated arguments. | M | 1 | T |
| NFR-SEC-07 | Sync security. | End-to-end encrypted and mutually authenticated by device keys; pairing codes expire after 5 minutes and work once. | M | 4 | T |
| NFR-SEC-08 | Vulnerability handling. | `SECURITY.md` names a private channel; critical fixes ship within 7 days of a confirmed report. | S | 1 | I |
| NFR-PRIV-01 | No telemetry. | No analytics, tracking or crash upload; the only network traffic is listed in FR-DAT-08 and starts from a user setting or action. | M | 1 | T |
| NFR-PRIV-02 | Data ownership. | All personal data is local, exportable (FR-DAT-05) and erasable (FR-DAT-06). What an optional account needs on a server can be deleted in the app (FR-SYN-10). | M | 1 | T |
| NFR-PRIV-03 | Privacy policy. | Published on the website and in-app; lists every host and what is sent. | M | 1 | I |
| NFR-PRIV-04 | Logs. | Logs redact tokens and keys, rotate at 10 MB with 5 files kept, and stay local. | M | 1 | T |

### 5.8 MNT: maintainability

| ID | Requirement | Target and how measured | Pri | Ph | Ver |
| --- | --- | --- | --- | --- | --- |
| NFR-MNT-01 | Modularity. | Crate dependency rules are enforced in CI; Tauri commands and UI hold no business logic (review checklist). | M | 0 | I |
| NFR-MNT-02 | Test strength. | Line coverage 90% or more in `chess-core`, `analysis` and `training`; no surviving mutants in changed code. | M | 1 | T |
| NFR-MNT-03 | Static analysis. | Zero clippy (pedantic) warnings, zero svelte-check errors, zero oxlint errors. | M | 0 | T |
| NFR-MNT-04 | Documentation. | Public Rust APIs documented (missing_docs denied); one ADR per cross-cutting decision; one spec per slice in `docs/specs`. | M | 0 | I |
| NFR-MNT-05 | Fast feedback. | Pull-request CI on all three OSes finishes in under 20 minutes. | S | 1 | A |
| NFR-MNT-06 | Reusability. | Core crates build and test without Tauri; a CLI build runs in CI. | S | 1 | T |
| NFR-MNT-07 | Dependency health. | No dependency more than one major version behind for over 90 days without an issue explaining why. | S | 1 | I |

### 5.9 FLEX and I18N: flexibility and localization

| ID | Requirement | Target and how measured | Pri | Ph | Ver |
| --- | --- | --- | --- | --- | --- |
| NFR-FLEX-01 | Supported platforms. | Windows 10 22H2 and 11 (x64, ARM64); macOS 13.3 or later (Apple Silicon, Intel), the first with Safari 16.4, which the styling toolkit needs; Linux x64 and ARM64 with WebKitGTK 4.1 (Ubuntu 22.04 or later, Fedora 40 or later); proposed mobile minimums iOS 16.4 and Android 10 with WebView 111, and Linux WebKitGTK 2.40 or later (Q-6). Windows 10 22H2 stays supported through v1 because Microsoft keeps updating WebView2 there until at least October 2028 (Q-23). | M | 1 | T |
| NFR-FLEX-02 | Installation. | Installs per user without administrator rights; uninstall keeps user data unless the user chooses to remove it. | M | 1 | D |
| NFR-FLEX-03 | Package formats. | NSIS and MSI, universal DMG, AppImage, deb and rpm; Flatpak after v1. | M | 1 | I |
| NFR-FLEX-04 | Startup environment check. | On an unsupported OS or webview, the app shows the minimum version and how to update, instead of a broken layout. | M | 1 | T |
| NFR-FLEX-05 | Data portability. | A backup made on any platform restores on any other. | M | 4 | T |
| NFR-I18N-01 | Externalized strings. | Zero hard-coded user-facing strings (lint). | M | 1 | T |
| NFR-I18N-02 | Languages and direction. | English in phase 1; French, Spanish and Arabic added in phase 2; in Arabic the layout mirrors and the board does not. | M | 2 | T |
| NFR-I18N-03 | Locale formats. | Dates, numbers and ratings follow the locale; localized SAN piece letters are optional. | S | 1 | T |
| NFR-I18N-04 | Text expansion and direction. | Every screen tolerates 40% longer strings without truncation, and mirrors for right-to-left text while the board does not (pseudo-locale screenshot tests). | M | 1 | T |

### 5.10 SAFE and LEG: safety and legal compliance

| ID | Requirement | Target and how measured | Pri | Ph | Ver |
| --- | --- | --- | --- | --- | --- |
| NFR-SAFE-01 | Protect the machine. | Engine hash capped at 25% of RAM; default threads leave one core free; analysis throttles when the OS reports thermal pressure. | M | 1 | T |
| NFR-SAFE-02 | Protect the disk. | Downloads check free space first and keep at least 1 GB free. | M | 1 | T |
| NFR-SAFE-03 | No dark patterns. | No streak-loss pressure, fake urgency, countdown offers or nagging notifications; checked in each UI review. | M | 1 | I |
| NFR-SAFE-04 | Photosensitivity. | No element flashes more than 3 times in any 1 s period (WCAG 2.3.1); checked on every animation token and on screen recordings of UF-01 to UF-05. | M | 1 | T |
| NFR-LEG-01 | GPL-3.0 compliance. | Source for every released build is public and tagged; licences ship in the app; Stockfish source is offered. | M | 1 | I |
| NFR-LEG-02 | Asset licences. | Every font, piece set, sound and data file is CC0, CC BY 4.0, CC BY-SA 4.0, OFL or otherwise GPL-compatible (NonCommercial licences are banned; the piece-art licence follows art direction decision 4) and listed in `THIRD_PARTY.md`; CI checks the list. | M | 0 | T |
| NFR-LEG-03 | No third-party brand material. | No Chessigma or Chess.com names, labels, text, pieces or sounds, where ordinary chess words for a move are allowed (C-8); content review before each release. | M | 1 | I |
| NFR-LEG-04 | Consumer sales rules. | Terms of sale, refund handling through the merchant of record, and trader contact details on store listings are in place before sales open. | M | 4 | I |
| NFR-LEG-05 | API terms. | Chess.com and Lichess clients follow each API’s published rules, including serial requests and an identifying User-Agent. | M | 1 | I |

## 6. Traceability

Every plan feature traces to the requirements that build it, the user flows that exercise it and the personas it serves, so nothing in the plan is unspecified and nothing specified lacks a reason. During the build, each requirement row gains the names of the tests that verify it, and the matrix is generated from the repository (`docs/specs` front matter plus test tags) so it cannot drift.

### 6.1 Plan features to requirements

Scores are the plan’s usefulness scores (5 core, 4 strong, 3 merged option). Personas: Cl Climber, Co Competitor, Cm Commuter.

| ID | Plan feature | Score | Phase | Tab | Functional requirements | User flows | Personas |
| --- | --- | --- | --- | --- | --- | --- | --- |
| P-01 | Game review: accuracy, labels, eval graph, best lines, explanations | 5 | 1 | Review | REV-01 to 09, 13, 17 to 20, 22 to 25; TOD-07; PLY-06 | UF-03 | Cl, Co, Cm |
| P-02 | Automatic import from Chess.com and Lichess, plus PGN | 5 | 1 | History | IMP-01 to 14; APP-03 | UF-01, UF-02 | Cl, Co, Cm |
| P-03 | Player report: sub-ratings, leaks, tactics collection, this year | 5 | 2 | History | RPT-01 to 11, 13; IMP-10; DB-06 | UF-12 | Cl, Co |
| P-04 | Daily plan built from weaknesses | 5 | 1 and 2 | Today | TOD-01 to 07, 09, 10; RPT-04 | UF-04 | Cl, Cm |
| P-05 | Rated puzzles with themes, rush mode | 5 | 1 | Train | TAC-01 to 04, 07, 09, 10; TOD-08 | UF-05 | Cl, Cm |
| P-06 | Puzzles from your own mistakes | 5 | 1 and 2 | Train | TAC-05, 06; REV-16; END-04 | UF-06 | Cl, Co, Cm |
| P-07 | Opening repertoire and spaced-repetition drill | 5 | 2 | Train | OPN-01 to 09; REV-13 | UF-07 | Co, Cl |
| P-08 | Human-like bots, win this position, blunder check | 5 | 2 | Train | PLY-01 to 08; RPT-09 | UF-09 | Cl, Cm |
| P-09 | Analysis board with engine and setup | 5 | 1 | Analyze | ANA-01 to 04, 06 to 09; REV-09; END-05 | UF-10 | Co, Cl |
| P-10 | Woodpecker cycles | 4 | 2 | Train | TAC-08 | UF-05 | Cl, Co |
| P-11 | Endgame trainer with tablebases | 4 | 2 | Train | END-01 to 05 | UF-08 | Cl, Co |
| P-12 | Vision: blindfold and coordinates | 4 | 2 | Train | VIS-01 to 03; TAC-11 | UF-05 (variant) | Cl |
| P-13 | Games database, position search, opening explorer | 4 | 1 and 2 | Analyze | DB-01 to 06; ANA-05 | UF-10 | Co |
| P-14 | Bulk analysis queue and deep pass | 5 | 1 | History | REV-10 to 12; APP-07; SYN-07 | UF-11 | Co, Cl |
| P-15 | Coach chat grounded in engine facts | 3 | 3 | Review | COA-01 to 03 | (phase 3) | Cl |
| P-16 | Guess the move on master games | new | 3 | Train | COA-04 | (phase 3) | Co |
| P-17 | Printable report | new | 3 | History | RPT-12 | (phase 3) | Co |
| P-18 | PGN annotation saved to file | new | 2 | Analyze | REV-15; ANA-03 | UF-10 | Co |
| P-19 | Platform: navigation, settings, palette, updates, accessibility | core | 0 to 1, 3 | All | APP-01 to 19; LIC-05, 06; ANA-09; REV-19 | UF-01, UF-15 | All |
| P-20 | Data: packs, backup, export, privacy controls | core | 1 | Settings | DAT-01 to 08; APP-14 | UF-16 | All |
| P-21 | Optional sign-in and sync between devices | core | 4 | Settings | SYN-01 to 10 | UF-14 | Cm, Cl |
| P-22 | One-time licence on computers, subscription for training on phones | core | 4 | Settings | LIC-01 to 04, 07; SYN-09 | UF-13 | All |
| P-23 | Training from clock data | new | 2 and 3 | Review, Train | REV-14; RPT-10; COA-05 | UF-03 | Cl, Cm |

### 6.2 Coverage check

- All 182 functional requirements trace to at least one plan feature, or for FR-UI to the art direction, which serves P-19 (the `Trace` column in section 4).
- All 23 plan features have at least one Must or Should requirement, except the phase 3 items P-15 to P-17, which are Could by design.
- Features cut in the plan (Elo calculator, chess clock, board setup guides, 10 brain games, leaderboards, advent calendar, Chrome extension, public API) have no requirement, on purpose.

### 6.3 Requirements by phase and priority

| Phase | Must | Should | Could | Total |
| --- | --- | --- | --- | --- |
| 0 Foundations (non-functional only) | 7 | 0 | 0 | 7 |
| 1 Desktop MVP and public beta | 129 | 36 | 2 | 167 |
| 2 Training on the desktop | 33 | 21 | 10 | 64 |
| 3 Profiles, coach and extras | 1 | 0 | 6 | 7 |
| 4 Phones, sync and sale | 15 | 4 | 0 | 19 |
| **Total** | **185** | **61** | **18** | **264** |

Functional and non-functional requirements are counted together (264 in total: 182 functional, 82 non-functional). Phase 1 is the heaviest because most non-functional requirements apply from the first public build.

## 7. User flows

Sixteen flows cover every journey a player takes through Chesson, each with its trigger, steps, the system work behind each step, its alternative and error paths, and the requirements it proves. UF-01 to UF-05 are the core journeys: they gate the Phase 1 beta and are automated as end-to-end tests on all three desktop OSes. A map of the tabs follows the list below, and UF-01 carries a flow diagram of first run and import.

**How to read a flow.** “User” is what the person does; “Screen” is what they see; “System” is the work behind it and the crate that owns it. Error paths are named E1, E2 and so on, and every error message follows NFR-USE-04.

| ID | Flow | Persona | Phase | Gate flow |
| --- | --- | --- | --- | --- |
| UF-01 | First run to a useful Today | All | 1 | Yes |
| UF-02 | Link an account and import games | Cl, Co, Cm | 1 | Yes |
| UF-03 | Review a game | All | 1 | Yes |
| UF-04 | Complete today’s plan | Cl, Cm | 1 | Yes |
| UF-05 | Solve rated puzzles and rush | Cl, Cm | 1 | Yes |
| UF-06 | Drill your own mistakes | All | 1 and 2 | No |
| UF-07 | Build and drill an opening repertoire | Co, Cl | 2 | Yes (phase 2) |
| UF-08 | Practise an endgame against the tablebase | Cl, Co | 2 | No |
| UF-09 | Play a bot or win back a thrown position | Cl, Cm | 2 | Yes (phase 2) |
| UF-10 | Analyse a position and search your games | Co | 1 and 2 | No |
| UF-11 | Analyse years of games in bulk | Co, Cl | 1 | No |
| UF-12 | Read the report and act on a weakness | Cl, Co | 2 | Yes (phase 2) |
| UF-13 | Buy the licence or the subscription | All | 4 | Yes (phase 4) |
| UF-14 | Sign in and sync a phone | Cm | 4 | Yes (phase 4) |
| UF-15 | Update the app | All | 1 | No |
| UF-16 | Back up, restore and recover | All | 1 | No |

_Figure: information architecture · tabs and Settings. The drawing is in the [reviewed document](https://claude.ai/artifact/YbY3Aw9YFiopPTNtu2DGfQ) and still shows four tabs, from before History and Review were two._

Every flow below starts from one of the five tabs or Settings; nothing lives outside them.

### UF-01 First run to a useful Today

**Goal.** A new user reaches a useful Today screen in under 2 minutes, with no tutorial. **Trigger.** First launch after install. **Precondition.** No local database.

| Step | User | Screen | System |
| --- | --- | --- | --- |
| 1 | Opens the app | Welcome: one sentence on what Chesson does, language picker (pre-filled from OS; from phase 2), Continue | `store` creates the database; settings defaults written |
| 2 | Types a Chess.com and/or Lichess username, or skips | Accounts: two optional fields, each checked live (green tick or “not found”) | `import` checks each username with one request |
| 3 | Picks a rating band and daily time (15, 30, 45 min), or skips | Goals: two segmented controls, Skip | Settings saved; defaults are 1200 to 1600 and 30 min |
| 4 | Presses Start | Today opens at once with a starter plan; jobs panel shows “Importing 1,240 games” and “Downloading puzzles 42 MB” | `import` and data-pack jobs start; `training` builds the starter plan |
| 5 | Starts the first task while jobs run | Puzzle or review task | First quick reviews arrive as games land |

**Alternatives and errors.**

- A1 No usernames: the plan uses puzzles only; Today shows “Add your games to get a plan built on your own mistakes” with one button.
- E1 Offline at first run: the app explains that puzzles need a one-time 42 MB download and offers PGN import, which works offline. Analysis board works at once.
- E2 Username not found: inline message under the field with the exact name checked; Continue stays enabled.
- E3 Download interrupted: the job pauses and resumes when the network returns (FR-DAT-01).

**Postcondition.** Settings saved; import and pack jobs running or finished; Today shows a plan. **Covers** FR-APP-01 to 03, FR-IMP-01, 02, FR-TOD-01, 03, FR-DAT-01, NFR-USE-01.

_Figure: UF-01 and UF-02 · first run and import. The drawing is in the [reviewed document](https://claude.ai/artifact/YbY3Aw9YFiopPTNtu2DGfQ)._

Import, pack download and quick reviews run in the background, so the player is never made to wait on a progress screen.

### UF-02 Link an account and import games

**Goal.** All of a user’s online games are in the local database and kept current. **Trigger.** First run (UF-01), or Settings > Your profile > Add an account, or dropping a PGN file anywhere.

| Step | User | Screen | System |
| --- | --- | --- | --- |
| 1 | Adds a username, or drops a PGN file or folder | Import sheet: source, filters (time controls, rated, date range), “These names are me” | `import` counts archives or games and shows the total |
| 2 | Confirms | Jobs panel: per-source progress with games stored and ETA | Chess.com archives fetched one at a time; Lichess streamed; PGN parsed in batches; duplicates skipped |
| 3 | Keeps using the app | A toast when done: “1,240 games imported, 3 skipped” with Details | `analysis` queues quick reviews of the 20 newest games |
| 4 | Later launches | Nothing to do; Today’s latest-game card updates | Incremental sync at start and every 6 hours with conditional requests |

**Alternatives and errors.**

- A1 OTB games: the user marks their OTB name as “me”, in the import sheet or in Settings > Your profile, so colours are right (FR-IMP-10).
- A2 Watched folder (desktop): new PGN files import without any action.
- E1 Rate limited (HTTP 429): the job shows “Waiting 60 s for Chess.com” and resumes by itself.
- E2 Malformed PGN games: import finishes; Details lists each failed game with line and reason, with “Copy report”.
- E3 App closed mid-import: the job resumes on next start without re-fetching finished months.
- E4 Account renamed or closed: sync shows the error on that account only, with Edit and Remove.

**Postcondition.** Games stored once each; analysis queued. **Covers** FR-IMP-01 to 13, FR-APP-07, 18, FR-REV-01.

### UF-03 Review a game

**Goal.** The user understands where the game turned and why. **Trigger.** Opening a game from Today’s latest-game card, the list in History, or a report link. The Review tab goes back to the last one.

| Step | User | Screen | System |
| --- | --- | --- | --- |
| 1 | Opens a game | Recap in front of the review: result, both accuracies and estimated ratings, moves of each kind; “Review” goes on (FR-REV-22). Then board (the largest square that fits), and on the right how good the move on the board was, the moves, the graph, and on a second tab the summary: result, both accuracies, performance rating, opening and departure move | Quick review loaded, or run now with a progress bar if missing |
| 2 | Reads the critical moments | Up to 5 moments listed by swing size, each with its label icon and one-line explanation | `analysis` computed moments and explanations from engine lines and motifs |
| 3 | Clicks a moment | Board jumps there; arrows show the best move and, if the other side has a strong answer, that one (FR-REV-24); explanation expands; “Best move” plays the better move on the board (FR-REV-23) | None new |
| 4 | Explores a line | Moves on the board start a variation with a live engine; “Back to game” appears | `engine` analyses each new position |
| 5 | Saves a lesson (optional) | “Train this” on a mistake | `training` creates a card (FR-REV-16) |
| 6 | Asks for more depth (optional) | “Deep review” with depth or time choice | Background job; result replaces the view when done, quick pass kept |

**Alternatives and errors.**

- A1 Keyboard only: arrows move through the game, N jumps to the next mistake, Enter on a moment opens it.
- A2 Screen reader: each move is announced with its label and evaluation; moments are a list of buttons.
- A3 Guess first (option): at each mistake the best move stays hidden until the user tries a move.
- E1 Engine crashed: the review keeps what is done, retries once, then shows “Engine stopped; partial review shown” with Retry.
- E2 Older engine version: a notice offers “Re-analyse with Stockfish 19” (FR-REV-17).

**Postcondition.** Review stored with versions; optional card or deep job created. **Covers** FR-REV-01 to 10, 13, 16, 19, 20, 22 to 25, NFR-A11Y-02, 03.

### UF-04 Complete today’s plan

**Goal.** The user does 15 to 30 minutes of the most useful practice and sees progress. **Trigger.** Opening the app (Today is the default screen).

| Step | User | Screen | System |
| --- | --- | --- | --- |
| 1 | Opens the app | Today: 3 task cards, each with a title, a time estimate and one reason line (“You lost 4 of your last 9 won positions”) | `training` built the plan at the day boundary from report weaknesses, due cards and new games |
| 2 | Starts task 1 | The matching trainer opens in a focused mode with a progress strip and Exit | Session tracked against the task |
| 3 | Finishes the task | A short result screen (score, time, change in rating) and “Next task” | Attempts stored; ratings and cards updated |
| 4 | Completes all tasks | Today shows the day as done and a quiet day count | Completion stored |

**Alternatives and errors.**

- A1 Replace a task (once a day): a different task from the next weakness appears.
- A2 Leave midway: progress is kept and the card shows “6 of 10 done”.
- A3 New game imported today: a “latest game” card appears above the tasks.
- E1 A task needs a missing pack (for example tablebases): the card shows “Needs a 1 GB download” with Download and Replace.

**Postcondition.** Attempts, ratings and cards updated. **Covers** FR-TOD-01 to 07, 10, NFR-SAFE-03.

### UF-05 Solve rated puzzles and rush

**Goal.** Tactical practice at the right difficulty. **Trigger.** Train > Tactics, or a Today task.

| Step | User | Screen | System |
| --- | --- | --- | --- |
| 1 | Opens Tactics | Default mode “Rated” starts at once; Options holds themes, Rush, Woodpecker and Blindfold | `training` picks a puzzle near the user’s rating in under 20 ms |
| 2 | Watches the opponent’s move, plays the answer | Board animates the setup move; the user’s move is checked | Each step is checked against the solution line |
| 3 | Solves or fails | Success: rating change and Next. Fail: wrong move marked, Retry or Show solution | Glicko-2 update; attempt stored with time |
| 4 | Reviews (optional) | “Analyze” or “Source game” | Opens ANA with the solution as a variation |

**Alternatives and errors.**

- A1 Rush: 3 or 5 minutes or survival; three misses end the run; best score shown.
- A2 Themed: the user picks forks; selection is limited to that theme.
- A3 Blindfold or vision drills follow the same loop with hidden pieces (FR-TAC-11, FR-VIS-01 to 03).
- E1 Pack not installed: an empty state offers the download with its size.

**Covers** FR-TAC-01 to 04, 07, 09 to 11, NFR-PERF-04.

### UF-06 Drill your own mistakes

**Goal.** Fix the exact errors the user makes in real games. **Trigger.** Train > Tactics > Your mistakes (appears after the first reviewed mistake), or a Today task.

1. The app shows due mistake cards first, each from a real game, with the date and opponent.
2. The user finds the move they missed; the app checks it against the engine’s unique best line.
3. On success the card’s interval grows (FSRS); on failure the app shows the original game moment and the explanation from the review, and the card comes back sooner.
4. A session summary lists the motifs practised and how many cards are due tomorrow.

**Errors.** E1 No reviewed games yet: empty state links to import. E2 A position has two equally good answers: it was never made into a card (FR-TAC-05). **Covers** FR-TAC-05, 06, FR-REV-16, FR-END-04.

### UF-07 Build and drill an opening repertoire

**Goal.** Know one’s repertoire moves by heart and fix gaps. **Trigger.** Train > Openings.

1. First visit: choose White or Black, then “From my games”, “Import PGN” or “Build on the board”.
2. “From my games” proposes a tree of the user’s moves played 3 or more times, with score per line; the user accepts or prunes branches.
3. The tree view shows gaps (popular replies with no answer) as warnings; the user fills them on the board, optionally checking the engine.
4. Drill: the app plays the opponent’s replies by popularity; the user answers. Due lines first; misses repeat in the session.
5. After any reviewed game that left the repertoire, Review shows where, with “Add this line” or “Drill the right move”.

**Errors.** E1 Transpositions: lines reaching the same position share one card. E2 Conflicting moves in imported PGN at one node: the app asks which to keep. **Covers** FR-OPN-01 to 09, FR-REV-13.

### UF-08 Practise an endgame against the tablebase

**Goal.** Convert or hold essential endgames. **Trigger.** Train > Endgames, a Today task, or a thrown endgame from the user’s games.

1. The user picks a theme (for example Lucena) or “From my games”.
2. The board shows the position, the goal (“Win” or “Draw”) and the move limit.
3. The user plays; the app answers with perfect defence from the tablebase.
4. On success, the next position; on failure, the app shows the move where the result changed and the correct move.

**Errors.** E1 Six- or seven-piece position offline: “Needs internet for positions with 6 or more pieces” and a skip. E2 Tablebase pack missing: offer the download, or use the online tablebase when connected. **Covers** FR-END-01 to 05.

### UF-09 Play a bot or win back a thrown position

**Goal.** Practise against human-like opponents, especially converting won positions. **Trigger.** Train > Play, a Today task, or “Play from here” in Analyze.

1. The user picks a persona (rating, style), colour and time control, or “Win this position”.
2. “Win this position” loads a position from the user’s own games where they were winning and did not win.
3. The game runs with optional blunder check and takebacks per settings.
4. At the end, the result is stored, the game is reviewed automatically, and conversion stats update.

**Errors.** E1 Bot model missing: download with size, or play Stockfish at limited strength with a note that it plays less like a human. E2 App closed mid-game: the game resumes with clocks paused. **Covers** FR-PLY-01 to 08, FR-RPT-09.

### UF-10 Analyse a position and search your games

**Goal.** Investigate any position and see where it occurred in the user’s games. **Trigger.** Analyze tab, paste a FEN or PGN, or a `chesson://` link.

1. The board opens with the engine running (lines, depth, evaluation bar).
2. The user sets up a position (editor or FEN) or plays moves; variations build a tree.
3. The explorer panel shows how the user has played from here and with what results; “Games” lists every game reaching the position.
4. The user annotates and saves the analysis as a game, or exports PGN.

**Errors.** E1 Illegal position: the editor names the rule broken and disables Analyse. E2 User engine fails to start: message with its log and a switch back to Stockfish. **Covers** FR-ANA-01 to 09, FR-DB-01 to 04, FR-END-05.

### UF-11 Analyse years of games in bulk

**Goal.** Every game has a review, so the report is complete. **Trigger.** History > Select all (or a filter) > Analyse, or the prompt after a large import.

1. The app shows the number of games, the estimated time at the chosen depth, and “Only when idle” and “Prevent sleep” options.
2. The queue runs newest first; the jobs panel shows progress and ETA; the tray icon shows a badge.
3. The user can pause, resume or cancel; quitting keeps the queue.
4. When done, one notification; the report recalculates.

**Errors.** E1 Laptop on battery: analysis drops to 2 threads (NFR-PERF-11). E2 Disk full: the queue pauses with a clear message (NFR-SAFE-02). **Covers** FR-REV-10 to 12, FR-APP-07, 08.

### UF-12 Read the report and act on a weakness

**Goal.** The user knows their top 3 weaknesses and starts fixing one. **Trigger.** History > Report (unlocked at 20 analysed games), or a Today reason line.

1. The report opens on a summary: estimated level, sub-ratings, top 3 weaknesses with points lost per 100 games.
2. The user opens a weakness: the evidence list shows the games and moves behind it.
3. “Train this” starts the matching drill (for example conversion via “Win this position”).
4. Filters (time control, dates, colour) recompute every section in under half a second.

**Errors.** E1 Too few games for a section (for example no endgames reached): that section explains what is missing. E2 Mixed engine versions: a banner with the share affected and “Re-analyse”. **Covers** FR-RPT-01 to 11, 13, FR-TOD-10.

### UF-13 Buy the licence or the subscription

**Goal.** A buyer can use what they paid for in under 1 minute. **Trigger.** Settings > Licence, or the About screen.

1. Desktop: “Buy” opens the merchant’s checkout in the browser; the key arrives by email.
2. The user pastes the key; the app checks it once online and stores the activation.
3. Phones: training offers the subscription, the purchase is the store’s own flow, and “Restore purchase” is in Settings.

**Errors.** E1 Offline when activating: the app stores the key and checks it at the next connection, with no loss of function meanwhile (behaviour per Q-1). E2 Key used on too many devices: message with a link to manage activations. E3 Refund: handled by the merchant; the key is revoked, behaviour per Q-1. **Covers** FR-LIC-01 to 04, 07.

### UF-14 Sign in and sync a phone

**Goal.** Desktop and phone share games, progress and repertoires. **Trigger.** Settings > Devices > Sync with another device.

1. The user signs in with Google or Apple in the browser, on the desktop and on the phone.
2. The desktop shows a QR code and a short code valid for 5 minutes.
3. The phone scans it; both screens show the other device’s name and ask to confirm.
4. The first sync runs; progress shows on both; data packs are downloaded separately on the phone.
5. Later syncs run whenever both are online; Settings shows the last sync time.

**Errors.** E1 Code expired: “Make a new code”. E2 Different app versions: “Update to sync” on the older device. E3 No direct path: sync uses a relay and says so, unless relays are off. E4 Lost phone: “Unpair” on the desktop revokes its key. E5 No account wanted: a sync file moves the data instead (FR-SYN-08). **Covers** FR-SYN-01 to 10, NFR-SEC-07.

### UF-15 Update the app

**Goal.** Updates are safe and never interrupt work. **Trigger.** Background check at start and every 24 hours.

1. The update downloads in the background and its signature is checked.
2. A quiet notice says “Update ready, installs on restart” with “Restart now”.
3. On restart, the database is backed up, migrations run, and “What’s new” opens once.

**Errors.** E1 Signature invalid: the update is discarded and the event logged. E2 Migration fails: rollback to the backup and keep the old version running (FR-DAT-07). **Covers** FR-LIC-05, 06, FR-DAT-07.

### UF-16 Back up, restore and recover

**Goal.** No user ever loses data. **Trigger.** Settings > Data, a scheduled backup, or a failed integrity check at startup.

1. Backup now writes a single file with the date and game count in its name; automatic backups keep the last 7.
2. Restore shows the backup’s date, game count and app version before replacing anything.
3. At startup, a failed integrity check opens a recovery screen offering the latest backup.

**Errors.** E1 Backup from a newer version: refused with “Update Chesson first”. E2 No backup exists: the recovery screen offers to export what can be read and start fresh. **Covers** FR-DAT-03 to 07, NFR-REL-03, 08.

### 7.1 Error handling rules for every flow

| Situation | What the user sees | What the system does |
| --- | --- | --- |
| Network missing | A quiet offline badge; features that need the network say so and why | Jobs pause and resume on reconnect |
| Network refused or rate limited | Waiting state with the service name and time | Back-off with retry; no parallel requests to Chess.com |
| Engine crash or hang | Partial result plus Retry | Engine restarted; job retried once, then marked failed |
| Missing data pack | Empty state with size and Download | Download job with hash check |
| Corrupt input (PGN, FEN) | Exactly which item failed and why | The rest continues; details copyable |
| Database problem | Recovery screen | Integrity check, backup restore, export of readable data |
| Low disk or battery | Clear notice and a paused job | Job paused; resumes when resolved |

## 8. Open questions, long-lead tasks and risks

Of these twenty-three questions, the ones marked “Decided” have Mush’s answer. The others need one; each has a recommended default, so work can continue on that default until Mush decides. Requirements that depend on an answer name the question (for example FR-LIC-01 names Q-1).

### 8.1 Questions for Mush

| ID | Question | Options | Recommended default | Blocks |
| --- | --- | --- | --- | --- |
| Q-1 | What does an official desktop build do without a licence key? | (a) Works fully; one polite reminder after 14 days, dismissable for good. (b) Works fully, but auto-update needs a key. (c) Trial, then limited. | Open. It is decided together with the prices; (b) would leave unpaid users on insecure versions | FR-LIC-01, UF-13; needed by phase 4 |
| Q-2 | How is the phone app sold? | (a) Paid download. (b) Free download with a one-time unlock. (c) Free download with a subscription for training. | Decided 23 December 2026: (c) | FR-LIC-03; needed by phase 4 |
| Q-3 | How many computers may one desktop key activate? | 3, 5 or unlimited | 5, with self-service deactivation | FR-LIC-01 |
| Q-4 | Should sub-ratings read as ratings (for example “Endgames 1450”) or as scores out of 100? | Rating-like or 0 to 100 | Rating-like: players rated 800+ think in ratings, and it makes the gap to their overall rating obvious | FR-RPT-02 |
| Q-5 | Should phone-to-desktop sync use public relays when no direct path exists? | On by default, or off by default | On, clearly disclosed, with a switch to turn it off or use your own relay | FR-SYN-06 |
| Q-6 | What are the minimum phone OS versions? | For example iOS 17 or 18; Android 10 or 12 | Decide at phase 4 kick-off from Tauri’s mobile support and store data at that time | NFR-FLEX-01 |
| Q-7 | Who checks chess content (explanations, openings, endgames, bot personas)? | Mush, a recruited strong player, or both | Decided 22 December 2026: Claude drafts, Mush spot-checks, and one player rated 1900 or more settles disputes | NFR-FUNC-05, FR-OPN-07 |
| Q-8 | Can you recruit 5 usability testers for phase 1 and about 15 beta testers? | Friends, club members, a chess forum or Discord | Start asking at the end of phase 0 | NFR-USE-02, phase 1 gate |
| Q-9 | Who builds the label benchmark (300+ games with expert labels)? | Community labelling, a paid titled player, or Claude plus your review | Decided 22 December 2026: Claude drafts labels from multi-engine consensus, Mush spot-checks, and one player rated 1900 or more settles disputed moves | NFR-FUNC-02 |
| Q-10 | Do you approve the delivery method in section 3, including a limit of 2 pull requests waiting for you and a weekly beta? | Approve, or change the limit or cadence | Decided 22 December 2026: approved, with a one-page spec per slice, at most 2 pull requests waiting for Mush, who merges each one, and a weekly test build once online import works | Section 3 |
| Q-11 | Which machines are the reference machines for timings (one desktop, one iPhone, one Android phone)? | Your own machines of that class, or named models we buy | Your 2022-class laptop (8 cores, 16 GB, NVMe) now; an iPhone 13 and a 6 GB 2022 Android in phase 4 | A-1, NFR-PERF |
| Q-12 | Should Chess960 or other variants ever be supported? | Never; later phase; phase 2 | Decided 22 December 2026: skip them at import and show how many were skipped; Chess960 stays optional for phase 2 (FR-IMP-14) | FR-IMP, A-5 |
| Q-13 | Does one installation need several player profiles (for example a shared family computer)? | One profile; several profiles in phase 3 | Decided 23 December 2026: several profiles, as the first work after phase 2 | A-6, FR-APP-19 |
| Q-14 | When does a training day start? | Local midnight; 04:00; user setting | Decided 22 December 2026: 04:00 local, so late-evening sessions count for that day | A-7, FR-TOD |
| Q-15 | Do the blunder-check rule (lose 20 win% points, as a Blunder does; 300 ms search) and the won-position rule (80% or more) feel right? Screenshots of Chessigma’s signed-in Blunder Shield and Conversion Trainer would help, without copying them. | Keep, or set other thresholds | Keep both; tune after beta | FR-PLY-05, A-10, FR-PLY-04 |
| Q-16 | What is the final product name? It changes the User-Agent, the link scheme, app identifiers and store listings. | Keep Chesson after a trademark search, or pick another | Decide before the phase 1 beta; I can run the trademark and store-name search | C-7, FR-APP, FR-LIC |
| Q-17 | Does Android keep features iPhone must drop (user UCI engines, watched folders, local LLM, overnight bulk analysis)? | Same cuts as iPhone; keep them on Android | Same cuts as iPhone in phase 4 for one codebase; revisit later | C-4, FR-SYN |
| Q-18 | Is the phase placement of features the plan does not place right: deep links and OS integration phase 1; watched folders, user engines, PGN annotations and multiple windows phase 2; time-trouble drills phase 4 (phase 3 since version 1.8)? | Approve or move items | Decided 22 December 2026: approved, with the phase changes of version 1.2 | Section 6.3 |
| Q-19 | How do Windows beta builds ship before SignPath Foundation approval, which needs a public release first? | Unsigned beta with SmartScreen warning; buy an individual certificate | Decided 22 December 2026: the first Windows beta is unsigned, with clear install notes; SignPath before v1.0, paid certificate as fallback | NFR-SEC, D-13 |
| Q-20 | Who writes the privacy policy and terms of sale, and is a lawyer review wanted? | I draft both, you approve; plus a lawyer review | Decided 22 December 2026: Claude drafts both from the no-telemetry design and Mush approves them; a one-off lawyer review before sales start in phase 4 | NFR-LEG, FR-LIC |
| Q-21 | Do tablets get their own layout or the phone layout? | Phone layout; desktop-like layout; own layout | Decided 22 December 2026: no separate tablet layout. The window rules decide, so a tablet gets the board on top in portrait and beside the panel in landscape (NFR-USE-06) | NFR-FLEX, phase 4 |
| Q-22 | Should bot games count in the report? | Excluded by default; included | Excluded by default with a setting to include them | A-13, FR-PLY-06, FR-RPT |
| Q-23 | Windows 10 reached end of support in October 2025. Does it stay a supported target, and for how long? | Drop it; keep 22H2 through v1; keep until 2028 | Decided 22 December 2026: keep 22H2 through v1 and review in 2028, since Microsoft updates WebView2 on it until at least October 2028 | NFR-FLEX-01 |

The art direction (https://claude.ai/artifact/YRbPf4R5CtASpJUF49vkWJ) has nine decisions. Mush approved the direction and the final Chesson Regular piece set on 20 December 2026, its layout rules on 22 December 2026, and the recommended answer to every other decision on 22 December 2026: Source Serif 4 for coach and commentary text (decision 2); the set refined in-house, with an illustrator review before the paid 1.0 if the budget allows (3); CC BY-SA 4.0 for Chesson’s own art (4); the six glyph badges on the board and in the move list, with words only in the review summary (5; replaced on 23 December 2026 by a seal for every move, FR-UI-03); light and dark following the system (6); all six boards and three palettes at launch, Tournament and Ivory and walnut by default, Diagram for exports (7); CC0 sounds for the beta, commissioned before the paid 1.0 (9). FR-UI-01 to 10 follow these answers. Still open: the final name (decision 8), to be decided before the Phase 1 beta ([#28](https://github.com/Shumini/Chesson/issues/28)).

#### Open items the developer closes

These need no decision from Mush; each closes with a spec change or an issue by the gate shown, and Mush approves any formula change at the gate review.

| ID | Item | Closed by | Affects |
| --- | --- | --- | --- |
| DI-1 | Starting puzzle rating (1500, 350, 0.06) and whether to seed it from imported online ratings | Phase 1 gate | A-8, FR-TAC |
| DI-2 | Woodpecker stall rule (25 points over 150 attempts) | Phase 2 | A-9, FR-TAC |
| DI-3 | Performance-rating formula in scoring.md; sub-rating formulas in a new report.md; Brilliant and Great thresholds | Phase 1 and 2 | A-11, FR-REV, FR-RPT, Q-4, Q-9 |
| DI-4 | Tuning defaults in A-12, confirmed or changed after beta feedback | Each gate | A-12 |
| DI-5 | Rating range Maia-2 supports and the size of the bot ladder | Phase 2 | FR-PLY |
| DI-6 | Oldest iOS, Android and WebKitGTK versions tested in CI against the CSS the UI really uses | Phase 1 (Linux), 3 (phones) | NFR-FLEX-01 |
| DI-7 | A master-games source whose licence allows redistribution | Phase 3 | FR-COA |
| DI-8 | The time of a quick review on the reference and floor machines; its node count is set since 1.7 ([#91](https://github.com/Shumini/Chesson/issues/91)) | Phase 1 | FR-REV-01, NFR-PERF-02, NFR-FUNC-02 |

#### Mapping from the earlier draft

The build thread’s draft SRS (handoff/requirements-draft.md) is folded into this document, which replaces it. Its open issues map as follows: OI-01→Q-11, OI-02→Q-12, OI-03→Q-13, OI-04→Q-14, OI-05→DI-1, OI-06→DI-2, OI-07 and OI-08→Q-15, OI-09 and OI-10→DI-3 and Q-9, OI-11→DI-4, OI-12→closed by FR-IMP-08 (cross-source duplicates), OI-13→Q-1 and Q-3, OI-14→Q-5, OI-15→Q-6 and DI-6, OI-16→Q-16, OI-17→Q-17, OI-18→Q-18, OI-19→Q-2, OI-20→Q-19, OI-21→Q-7, OI-22→DI-5, OI-23→Q-20, OI-24→Q-21, OI-25→DI-7, OI-26→Q-22, OI-27→Q-23. Its use cases map to user flows: UC-01→UF-01 and UF-02, UC-02→UF-03, UC-03→UF-04, UC-04→UF-05, UC-05→UF-07, UC-06→UF-09, UC-07→UF-10, UC-08→UF-16, UC-09→UF-14, UC-10→UF-13.

### 8.2 Long-lead tasks by phase

These take days to weeks outside our control, so each starts one phase before it is needed (section 3.3). Only Mush can do the ones marked “Mush”.

| Needed by | Task | Who | Lead time |
| --- | --- | --- | --- |
| Phase 1 beta | Make the repository public | Mush | Minutes, after a secrets scan |
| Phase 1 beta | Apple Developer Program enrolment (macOS signing and notarization) | Mush | Days |
| Phase 1 beta | Final name, trademark search and domain | Mush | Weeks |
| Phase 1 beta | Privacy policy and website | Claude drafts, Mush approves | Days |
| Phase 2 | Windows signing before v1.0: SignPath Foundation needs a public release first, so apply after the first beta, which is unsigned on Windows (Q-19); a paid individual certificate is the fallback | Mush, Claude prepares | Weeks |
| Phase 4 sale | Merchant of record account, terms of sale and refund policy | Mush | Days to weeks |
| Phase 4 sale | Trader contact details (address, phone, email) for EU listings | Mush | Days |
| Phase 4 | Google Play developer account; new personal accounts must run a closed test before production (12 testers opted in for 14 days, per [Google Play’s](https://support.google.com/googleplay/android-developer/answer/14151465?hl=en)[ rule](https://support.google.com/googleplay/android-developer/answer/14151465?hl=en)) | Mush and testers | 3 weeks or more |
| Phase 4 | App Store listing and first review | Mush and Claude | 1 to 2 weeks |

### 8.3 Requirement risks

| Risk | Effect | Mitigation |
| --- | --- | --- |
| Label agreement target (NFR-FUNC-02) is not reachable with our thresholds | Users distrust reviews | Benchmark early in phase 1; tune thresholds; publish the spec and the agreement score |
| Report sub-ratings feel arbitrary | Report ignored, daily plan loses credibility | Every number links to evidence (FR-RPT-03); method published; content reviewer checks on real profiles |
| Maia-2 strength range does not cover 800 to 1100 well | Weak bots for the Climber persona | Benchmark at phase 2 kick-off; fall back to a weakened engine with a clear note |
| Too many Must requirements in phase 1 (`pnpm req:report` counts them) | Beta slips | Most phase 1 Musts are non-functional and enforced by CI from phase 0; review the list at the phase 1 kick-off and move anything not needed for UF-01 to UF-05 to phase 2 with Mush’s approval |
| iOS limits break parity | Phone users miss features | Cuts are fixed and listed (C-4); phones receive desktop analyses by sync |

### 8.4 Sources

All opened on 17 December 2026: [Chesson master plan](https://claude.ai/artifact/Q3XBZaSXbC47UNGhCmqFaz); [scoring spec in the repository](https://github.com/Shumini/Chesson/blob/main/docs/spec/scoring.md); [GitHub Spec Kit](https://github.github.com/spec-kit/); [Thoughtworks Technology Radar on Spec Kit](https://www.thoughtworks.com/radar/languages-and-frameworks/github-spec-kit); [Shape Up, chapter 1](https://basecamp.com/shapeup/0.3-chapter-01). Standards cited by name: ISO/IEC/IEEE 29148:2018, ISO/IEC 25010:2023, WCAG 2.2. A reference document shared by the project owner set the minimum structure: objectives, boundaries, stakeholders, functional and non-functional requirements, traceability and user flows.

Added with the merge on 17 December 2026: [Chesson art direction](https://claude.ai/artifact/YRbPf4R5CtASpJUF49vkWJ) (source of FR-UI and NFR-USE-09); [Microsoft Edge support lifecycle](https://learn.microsoft.com/en-in/deployedge/microsoft-edge-support-lifecycle) and [Windows Central on Edge and WebView2 updates for Windows 10 until 2028](https://www.windowscentral.com/microsoft/windows-10/microsoft-edge-support-windows-10-until-2028-for-free) (Q-23); the build thread’s draft SRS, handoff/requirements-draft.md in the project files (source of sections 1.4, 2.5 to 2.7, FR-ACC and the questions Q-11 to Q-23).
