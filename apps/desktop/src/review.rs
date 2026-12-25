//! The commands of the review: the game that is open, what the engines found in it, and what can be taken away from it.
#![allow(
    clippy::needless_pass_by_value,
    reason = "Tauri commands receive owned arguments"
)]

use std::{path::PathBuf, sync::Arc};

use chesson_analysis::{Eval, Kind, Label, Line};
use chesson_core::san_line;
use chesson_review::{Opened, Reviewer, Session, Status, annotate};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{Runtime, State, ipc::Channel};
use tauri_plugin_dialog::DialogExt;

use crate::{
    analyze::{Analyze, ScoreDto, StudyDto},
    commands::{AppError, run_blocking},
    explanation::ExplanationDto,
    library::{GameId, capitalized, count, no_such_game},
    store::SharedStore,
    watch::{Page, Waker, follow},
};

/// The largest picture that is saved. One of the board is far smaller.
const MAX_PICTURE_BYTES: usize = 20_000_000;

/// The review on the screen. It belongs to the app, so it goes on while the player looks at another screen.
#[derive(Clone)]
pub(crate) struct Reviews(Arc<Desk>);

struct Desk {
    store: SharedStore,
    session: Session,
    page: Page<ReviewDto>,
    changed: Waker,
}

impl Reviews {
    pub(crate) fn new(store: SharedStore, reviewer: Reviewer) -> Self {
        let (changed, wakes) = Waker::new();
        let (library, new) = (store.clone(), changed.clone());
        let session = Session::new(
            reviewer,
            move |game, made_with, review, insights| {
                library.with(|store| store.save_review(game, made_with, review, insights))
            },
            move || new.wake(),
        );
        let desk = Arc::new(Desk {
            store,
            session,
            page: Page::default(),
            changed,
        });
        follow(wakes, Arc::downgrade(&desk), |desk| {
            if let Some(opened) = desk.session.opened() {
                desk.page.tell((&opened).into());
            }
        });
        Self(desk)
    }
}

/// What is known about the game that is open.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ReviewDto {
    game: GameId,
    status: ReviewStatusDto,
    /// How many positions are known, and how many there are.
    done: u32,
    of: u32,
    /// The first half-move that is in no known opening, counted from 1.
    leaves_theory_at: Option<u32>,
    white: PlayerReviewDto,
    black: PlayerReviewDto,
    /// The half-moves with which these begin.
    middlegame: Option<u32>,
    endgame: Option<u32>,
    /// The moves that decided the game, the largest swing first.
    moments: Vec<MomentDto>,
    /// The start position and the ones after each move, as far as they are known without a gap.
    positions: Vec<ReviewedPositionDto>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum ReviewStatusDto {
    Reviewing,
    Done,
    /// The engine failed. Opening the game again goes on from here.
    Stopped {
        reason: String,
        /// The last lines the engine wrote about itself.
        last_words: Vec<String>,
    },
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PlayerReviewDto {
    /// From 0 to 100. `null` for a player who made no move.
    #[specta(type = Option<specta_typescript::Number>)]
    accuracy: Option<f64>,
    /// The rating of players who are as accurate as this. `null` after too few moves.
    rating: Option<u32>,
    /// How many moves of each kind, the best kind first.
    counts: Vec<LabelCountDto>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LabelCountDto {
    label: LabelDto,
    moves: u32,
}

/// How good a move was, or that it is known theory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) enum LabelDto {
    Brilliant,
    Great,
    Best,
    Excellent,
    Good,
    Book,
    Inaccuracy,
    Mistake,
    Miss,
    Blunder,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MomentDto {
    /// The half-move, counted from 1.
    ply: u32,
    /// How many points of their chance to win the mover lost.
    #[specta(type = specta_typescript::Number)]
    loss: f64,
    /// The mover could have won.
    is_missed_win: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ReviewedPositionDto {
    /// How likely White wins, from 0 to 100.
    #[specta(type = specta_typescript::Number)]
    white_percent: f64,
    score: ScoreDto,
    /// The best lines from here, best first. None where the game is over.
    lines: Vec<ReviewLineDto>,
    /// The move that led here. `null` for the start position.
    played: Option<PlayedDto>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ReviewLineDto {
    score: ScoreDto,
    /// The first move in UCI notation, for the arrow.
    first: String,
    /// The moves in SAN.
    sans: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PlayedDto {
    label: LabelDto,
    /// From 0 to 100.
    #[specta(type = specta_typescript::Number)]
    accuracy: f64,
    /// The best move instead of it, in UCI notation. The move itself if there was no better one.
    best: String,
    /// What was wrong with it. `null` for a move that is no Inaccuracy, Mistake or Blunder.
    explanation: Option<ExplanationDto>,
}

impl From<Kind> for LabelDto {
    fn from(kind: Kind) -> Self {
        match kind {
            Kind::Book => Self::Book,
            Kind::Judged(Label::Brilliant) => Self::Brilliant,
            Kind::Judged(Label::Great) => Self::Great,
            Kind::Judged(Label::Best) => Self::Best,
            Kind::Judged(Label::Excellent) => Self::Excellent,
            Kind::Judged(Label::Good) => Self::Good,
            Kind::Judged(Label::Inaccuracy) => Self::Inaccuracy,
            Kind::Judged(Label::Mistake) => Self::Mistake,
            Kind::Judged(Label::Miss) => Self::Miss,
            Kind::Judged(Label::Blunder) => Self::Blunder,
        }
    }
}

impl PlayerReviewDto {
    fn of(opened: &Opened, is_white: bool) -> Self {
        let review = &opened.review;
        let counts = Kind::ALL.into_iter().map(|kind| LabelCountDto {
            label: kind.into(),
            moves: review.count(is_white, kind, opened.known_plies),
        });
        let (accuracy, rating) = if is_white {
            (review.accuracy.white, review.rating.white)
        } else {
            (review.accuracy.black, review.rating.black)
        };
        Self {
            accuracy,
            rating,
            counts: counts.collect(),
        }
    }
}

impl ReviewLineDto {
    /// `None` for a line that can't be played, which only a damaged library has.
    fn of(fen: &str, line: &Line) -> Option<Self> {
        Some(Self {
            score: line.score.into(),
            first: line.moves.first()?.clone(),
            sans: san_line(fen, &line.moves).ok()?,
        })
    }
}

impl From<&Opened> for ReviewDto {
    fn from(opened: &Opened) -> Self {
        let review = &opened.review;
        let known = review.positions.iter().zip(&opened.insights);
        let positions = known.zip(opened.game.fens()).enumerate();
        Self {
            game: GameId(opened.id),
            status: match &opened.status {
                Status::Reviewing => ReviewStatusDto::Reviewing,
                Status::Done => ReviewStatusDto::Done,
                Status::Stopped { reason, last_words } => ReviewStatusDto::Stopped {
                    reason: capitalized(reason),
                    last_words: last_words.clone(),
                },
            },
            done: count(opened.done as u64),
            of: count(opened.of as u64),
            leaves_theory_at: opened.leaves_theory_at().map(|ply| count(ply as u64)),
            white: PlayerReviewDto::of(opened, true),
            black: PlayerReviewDto::of(opened, false),
            middlegame: review.phases.middlegame,
            endgame: review.phases.endgame,
            moments: review
                .moments(&opened.game)
                .into_iter()
                .map(|moment| MomentDto {
                    ply: moment.ply,
                    loss: moment.loss,
                    is_missed_win: moment.is_missed_win,
                })
                .collect(),
            positions: positions
                .map(|(ply, ((position, insight), fen))| ReviewedPositionDto {
                    white_percent: position.white_win,
                    score: position.found.score.into(),
                    lines: position
                        .found
                        .lines
                        .iter()
                        .filter_map(|line| ReviewLineDto::of(&fen, line))
                        .collect(),
                    played: Option::zip(
                        position.played.as_ref(),
                        review.kind(ply, opened.known_plies),
                    )
                    .map(|(played, kind)| PlayedDto {
                        label: kind.into(),
                        accuracy: played.accuracy,
                        best: played.best.clone(),
                        explanation: insight.explanation.as_ref().map(Into::into),
                    }),
                })
                .collect(),
        }
    }
}

impl From<Eval> for ScoreDto {
    fn from(eval: Eval) -> Self {
        match eval {
            Eval::Cp(value) => Self::Cp { value },
            Eval::Mate(value) => Self::Mate { value },
        }
    }
}

/// Sends the review of the game that is open to the page, now and whenever more is known.
#[tauri::command]
pub(crate) fn watch_review(reviews: State<'_, Reviews>, events: Channel<ReviewDto>) {
    reviews.0.page.listen(events);
    reviews.0.changed.wake();
}

/// A game to review, as it is opened.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OpenedGameDto {
    game: crate::library::GameDto,
    /// The game's moves, with those that the player tried in it before.
    study: StudyDto,
}

/// Opens a game to review. If it has no review yet, that starts. If the review stopped, it goes on.
#[tauri::command]
pub(crate) async fn open_review(
    analyze: State<'_, Analyze>,
    reviews: State<'_, Reviews>,
    id: GameId,
) -> Result<OpenedGameDto, AppError> {
    let (analyze, desk) = (analyze.inner().clone(), Arc::clone(&reviews.0));
    run_blocking(move || {
        let (summary, game, review) = desk.store.with(|store| {
            let summary = store.summary(id.0)?;
            Ok((summary, store.game(id.0)?, store.review(id.0)?))
        })?;
        let (Some(summary), Some(game)) = (summary, game) else {
            return Err(no_such_game());
        };
        let study = analyze.review(id, &game.pgn)?;
        let opened = desk.session.open(id.0, &game.pgn, review);
        opened.map_err(|e| AppError::InvalidInput(capitalized(&e.to_string())))?;
        // The game can be reviewed all the same.
        if let Err(e) = desk.store.with(|store| store.keep_last_review(id.0)) {
            tracing::warn!("the last review was not kept: {e}");
        }
        Ok(OpenedGameDto {
            game: summary.into(),
            study,
        })
    })
    .await?
}

/// The game that was reviewed last, also before the app was closed. `null` if there is none in the library.
#[tauri::command]
pub(crate) async fn last_review(
    reviews: State<'_, Reviews>,
) -> Result<Option<crate::library::GameDto>, AppError> {
    let desk = Arc::clone(&reviews.0);
    run_blocking(move || {
        let last = desk.store.with(|store| store.last_review())?;
        Ok(last.map(Into::into))
    })
    .await?
}

/// The game that is reviewed in PGN, with the marks, the evaluations and the better lines, and the moves that the player
/// tried.
#[tauri::command]
pub(crate) fn review_pgn(
    analyze: State<'_, Analyze>,
    reviews: State<'_, Reviews>,
) -> Result<String, AppError> {
    let Some((id, mut tree)) = analyze.reviewed() else {
        return Err(no_such_game());
    };
    if let Some(opened) = reviews.0.session.opened().filter(|open| open.id == id.0) {
        annotate(&mut tree, &opened.review)?;
    }
    Ok(tree.to_pgn())
}

#[derive(Debug, Clone, Copy, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) enum PictureKindDto {
    Png,
    Svg,
}

impl PictureKindDto {
    fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Svg => "svg",
        }
    }

    /// Whether this looks like such a picture, because the page is not trusted to write any other file.
    fn is_kind_of(self, bytes: &[u8]) -> bool {
        match self {
            Self::Png => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
            Self::Svg => bytes.starts_with(b"<svg "),
        }
    }
}

/// Saves a picture of the board where the player wants it. Returns whether they chose a place. `name` is what the file
/// dialog suggests.
#[tauri::command]
pub(crate) async fn save_picture<R: Runtime>(
    app: tauri::AppHandle<R>,
    kind: PictureKindDto,
    name: String,
    bytes: Vec<u8>,
) -> Result<bool, AppError> {
    if bytes.len() > MAX_PICTURE_BYTES || !kind.is_kind_of(&bytes) {
        return Err(AppError::InvalidInput(
            "This is not a picture of a board.".to_owned(),
        ));
    }
    let extension = kind.extension();
    let dialog = app.dialog().file();
    let dialog = dialog
        .add_filter(extension.to_uppercase(), &[extension])
        .set_file_name(format!("{}.{extension}", file_name(&name)));
    run_blocking(move || {
        let Some(path) = dialog.blocking_save_file() else {
            return Ok(false);
        };
        let path: PathBuf = path
            .into_path()
            .map_err(|e| AppError::InvalidInput(e.to_string()))?;
        std::fs::write(path, bytes)
            .map_err(|e| AppError::InvalidInput(format!("The picture could not be saved: {e}")))?;
        Ok(true)
    })
    .await?
}

/// What every system accepts as the name of a file.
fn file_name(name: &str) -> String {
    let kept = |c: char| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | ',');
    let name: String = name.chars().filter(|&c| kept(c)).take(80).collect();
    let name = name.trim();
    if name.is_empty() { "board" } else { name }.to_owned()
}

#[cfg(test)]
mod tests {
    use std::{sync::mpsc, time::Duration};

    use chesson_engine::Program;
    use chesson_net::Client;
    use chesson_review::testing::Scripted;
    use chesson_secrets::Keychain;
    use serde_json::{Value, json};
    use tauri::{
        App, Manager,
        async_runtime::block_on,
        ipc::InvokeResponseBody,
        test::{MockRuntime, mock_app},
    };

    use super::*;
    use crate::{
        analyze::{BoardDto, StudyAnswerDto, StudyChangeDto, change_study, study_pgn},
        library::Library,
    };

    const PGN: &str =
        "[White \"Ann\"]\n[Black \"Ben\"]\n[Date \"2026.12.01\"]\n\n1. e4 e5 2. Nf3 a5 3. Bc4 *";

    fn start(folder: &std::path::Path, searcher: Scripted) -> App<MockRuntime> {
        let app = mock_app();
        let library = Library::for_test(folder, Client::new(), Keychain::in_memory());
        let reviewer = Reviewer::new(searcher);
        let store = library.store.clone();
        app.manage(Reviews::new(store.clone(), reviewer.clone()));
        let training = library.training.clone();
        let program = Program::new("not-used");
        app.manage(Analyze::new(store, program, reviewer, training));
        app.manage(library);
        app
    }

    fn insert(app: &App<MockRuntime>, pgn: &str) -> GameId {
        let (_, parsed) = chesson_core::GameTree::from_pgn(pgn)
            .unwrap()
            .tree
            .to_game()
            .unwrap();
        let store = &app.state::<Reviews>().0.store;
        let source = "pgn";
        let games = [chesson_store::NewGame {
            source,
            pgn,
            parsed: &parsed,
        }];
        store.with(|store| store.insert_games(&games)).unwrap();
        let newest = chesson_store::GameQuery {
            limit: 1,
            ..Default::default()
        };
        GameId(store.with(|store| store.games(&newest)).unwrap().games[0].id)
    }

    fn open(app: &App<MockRuntime>, id: GameId) -> Result<OpenedGameDto, AppError> {
        block_on(open_review(app.state(), app.state(), id))
    }

    fn follow(app: &App<MockRuntime>) -> impl Fn(&str) -> Value {
        let (sender, events) = mpsc::channel::<Value>();
        let page = Channel::new(move |event| {
            if let InvokeResponseBody::Json(event) = event {
                // The test may have ended.
                let _ = sender.send(serde_json::from_str(&event).unwrap());
            }
            Ok(())
        });
        watch_review(app.state(), page);
        move |kind| loop {
            let review = events.recv_timeout(Duration::from_secs(30)).unwrap();
            if review["status"]["kind"] == kind {
                return review;
            }
        }
    }

    fn change(
        app: &App<MockRuntime>,
        board: BoardDto,
        at: u32,
        change: StudyChangeDto,
    ) -> Result<(Value, u32), AppError> {
        match block_on(change_study(app.state(), board, at, change))? {
            StudyAnswerDto::Changed { study, at, .. } => {
                Ok((serde_json::to_value(study).unwrap(), at))
            }
            StudyAnswerDto::Refused { reason } => panic!("{reason:?}"),
        }
    }

    // Verifies: FR-REV-01, FR-REV-02, FR-REV-13, FR-DB-01
    #[test]
    fn a_game_is_opened_reviewed_and_kept() {
        let folder = tempfile::tempdir().unwrap();
        let app = start(folder.path(), Scripted::default());
        let id = insert(&app, PGN);
        let next = follow(&app);
        let opened = open(&app, id).unwrap();
        assert_eq!(
            opened.game.opening.as_deref(),
            Some("King's Knight Opening")
        );
        assert_eq!(opened.game.white_accuracy, None);
        let review = next("done");
        assert_eq!((&review["done"], &review["of"]), (&json!(6), &json!(6)));
        assert_eq!(review["game"], json!(id));
        assert_eq!(review["leavesTheoryAt"], 4);
        let positions = review["positions"].as_array().unwrap();
        assert_eq!(positions.len(), 6);
        assert_eq!(positions[0]["played"], Value::Null);
        assert_eq!(
            positions[1]["played"]["best"],
            positions[0]["lines"][0]["first"]
        );
        let moves = |side: &str| {
            let counts = review[side]["counts"].as_array().unwrap();
            assert_eq!(counts.len(), 10);
            counts
                .iter()
                .map(|count| count["moves"].as_u64().unwrap())
                .sum::<u64>()
        };
        assert_eq!((moves("white"), moves("black")), (3, 2));
        // The moves up to 2. Nf3 are in the openings (FR-UI-03).
        let labels: Vec<_> = positions[1..]
            .iter()
            .map(|position| position["played"]["label"].as_str().unwrap())
            .collect();
        assert_eq!(labels[..3], ["book"; 3]);
        assert!(!labels[3..].contains(&"book"));
        // Nobody made a mistake, so the best line is enough everywhere (FR-REV-02).
        let has_one_line = |position: &Value| position["lines"].as_array().unwrap().len() == 1;
        assert!(positions.iter().all(has_one_line));

        // It is in the library from now on.
        let again = open(&app, id).unwrap();
        // Numbers in JSON are read with a last digit that may differ.
        let accuracy = review["white"]["accuracy"].as_f64().unwrap();
        assert!((again.game.white_accuracy.unwrap() - accuracy).abs() < 1e-9);
        let app = start(folder.path(), Scripted::stopping_after(0));
        let next = follow(&app);
        open(&app, id).unwrap();
        assert_eq!(next("done")["positions"], review["positions"]);
        assert!(open(&app, GameId(99)).is_err());
    }

    // Verifies: FR-REV-25
    #[test]
    fn the_game_that_was_opened_last_is_known_after_a_restart() {
        let folder = tempfile::tempdir().unwrap();
        let last = |app: &App<MockRuntime>| {
            let last = block_on(last_review(app.state())).unwrap();
            last.map(|game| game.id)
        };
        let app = start(folder.path(), Scripted::default());
        assert_eq!(last(&app), None);
        let id = insert(&app, PGN);
        open(&app, id).unwrap();
        // One that can't be opened doesn't take its place.
        assert!(open(&app, GameId(99)).is_err());
        let app = start(folder.path(), Scripted::default());
        assert_eq!(last(&app), Some(id));
    }

    // Verifies: NFR-REL-02, UF-03
    #[test]
    fn a_review_that_stopped_shows_what_is_done_and_goes_on() {
        let folder = tempfile::tempdir().unwrap();
        // An engine takes 16 positions at a time, and the game has 20.
        let app = start(folder.path(), Scripted::stopping_after(18));
        let pgn = "1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 4. Ba4 Nf6 5. O-O Be7 6. Re1 b5 7. Bb3 d6 8. c3 O-O 9. h3 Nb8 10. d4 *";
        let id = insert(&app, pgn);
        let next = follow(&app);
        open(&app, id).unwrap();
        let review = next("stopped");
        assert_eq!(review["positions"].as_array().unwrap().len(), 18);
        assert_eq!(review["status"]["lastWords"], json!(["out of ideas"]));
        assert_eq!(review["status"]["reason"], "The engine stopped twice");
        open(&app, id).unwrap();
        assert_eq!(next("done")["done"], 20);
    }

    // Verifies: FR-REV-09
    #[test]
    fn moves_are_tried_beside_the_game_and_taken_to_the_analysis() {
        let folder = tempfile::tempdir().unwrap();
        let app = start(folder.path(), Scripted::default());
        let id = insert(&app, PGN);
        open(&app, id).unwrap();
        let play = |mv: &str| StudyChangeDto::Play {
            uci_or_san: mv.to_owned(),
        };
        let (_, c5) = change(&app, BoardDto::Review, 1, play("c5")).unwrap();
        let delete = |id| StudyChangeDto::Delete { id };
        assert!(change(&app, BoardDto::Review, 1, delete(2)).is_err());
        let main = StudyChangeDto::MakeMainLine { id: c5 };
        assert!(change(&app, BoardDto::Review, c5, main).is_err());
        let clear = StudyChangeDto::Clear;
        assert!(change(&app, BoardDto::Review, c5, clear).is_err());

        // The game is opened again: what was tried is still there.
        let study = serde_json::to_value(open(&app, id).unwrap().study).unwrap();
        assert_eq!(study["moves"][1]["children"], json!([2, c5]));
        assert_eq!(study_pgn(app.state()).lines().last(), Some("*"));
        let take = StudyChangeDto::OpenReview { from: c5 };
        let (study, at) = change(&app, BoardDto::Analysis, 0, take).unwrap();
        assert_eq!((at, &study["white"]), (c5, &json!("Ann")));
        assert!(study_pgn(app.state()).contains("(1... c5)"));
        // There it is the player's own.
        change(&app, BoardDto::Analysis, c5, delete(2)).unwrap();

        // Another game starts afresh.
        let other = insert(&app, "[Date \"2026.12.02\"]\n\n1. d4 d5 *");
        let study = open(&app, other).unwrap().study;
        let study = serde_json::to_value(study).unwrap();
        assert_eq!(
            (study["moves"].as_array().unwrap().len(), &study["canUndo"]),
            (3, &json!(false))
        );
    }

    // Verifies: FR-REV-20
    #[test]
    fn the_review_is_copied_as_a_game_that_comes_back() {
        let folder = tempfile::tempdir().unwrap();
        let app = start(folder.path(), Scripted::default());
        assert!(review_pgn(app.state(), app.state()).is_err());
        let id = insert(&app, PGN);
        let next = follow(&app);
        open(&app, id).unwrap();
        next("done");
        let pgn = review_pgn(app.state(), app.state()).unwrap();
        assert!(pgn.contains("[%eval "));
        let again = chesson_core::GameTree::from_pgn(&pgn).unwrap();
        assert!(!again.has_cut_lines);
        assert_eq!(again.tree.to_pgn(), pgn);
        let moves = |pgn: &str| {
            let tree = chesson_core::GameTree::from_pgn(pgn).unwrap().tree;
            tree.to_game().unwrap().1.moves
        };
        assert_eq!(moves(&pgn), moves(PGN));
    }

    #[test]
    fn only_pictures_are_saved_under_names_that_every_system_takes() {
        assert!(PictureKindDto::Svg.is_kind_of(b"<svg xmlns=\"\">"));
        assert!(!PictureKindDto::Svg.is_kind_of(b"#!/bin/sh"));
        assert!(!PictureKindDto::Png.is_kind_of(b"<svg "));
        assert_eq!(file_name("Ann - Ben, 12"), "Ann - Ben, 12");
        assert_eq!(file_name("../../a:b\\c"), "abc");
        assert_eq!(file_name(" .. "), "board");
    }
}
