//! A game with its side lines and comments (FR-ANA-03).

use std::fmt::Write;

use shakmaty::{CastlingMode, Chess, Position, san::SanPlus, uci::UciMove};

use crate::{
    CoreError, GameStatus, ParsedGame, PgnGames, RawGame, STARTING_FEN,
    pgn::{damaged, find_header, is_standard_chess, text_of, unescape},
    pgn_lexer::{Lexer, Token, Word},
    position::{outcome_text, parse_position, resolve_move, status_of, to_fen},
};

/// How long a line of exported moves gets.
const LINE_WIDTH: usize = 80;

/// A place in a tree: a move, or [`MoveId::START`]. It stays the same for as long as the move is there.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MoveId(pub u32);

impl MoveId {
    /// The start position, before any move.
    pub const START: Self = Self(0);

    fn index(self) -> usize {
        self.0 as usize
    }
}

/// A move in a tree, or the start position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeMove {
    /// The move before it. `None` for the start position only.
    pub parent: Option<MoveId>,
    /// What was played next: first the line this one goes on with, then the side lines.
    pub children: Vec<MoveId>,
    /// The move in standard algebraic notation. Empty for the start position.
    pub san: String,
    /// The move in UCI notation. Empty for the start position.
    pub uci: String,
    /// The position after the move, as FEN.
    pub fen: String,
    /// Whether it gives check.
    pub is_check: bool,
    /// Whether the game can go on from here.
    pub status: GameStatus,
    /// What was written about it, without the commands in it.
    pub comment: String,
    /// Commands from comments, such as `[%clk 0:05:00]`. Kept, because other programs know what they mean.
    pub commands: Vec<String>,
    /// Judgements of the move as PGN's numeric codes, such as 1 for `!`.
    pub glyphs: Vec<u8>,
}

impl TreeMove {
    fn new(parent: Option<MoveId>, pos: &Chess, san: String, uci: String) -> Self {
        Self {
            parent,
            children: Vec::new(),
            san,
            uci,
            fen: to_fen(pos),
            is_check: pos.is_check(),
            status: status_of(pos),
            comment: String::new(),
            commands: Vec::new(),
            glyphs: Vec::new(),
        }
    }

    /// Adds the text of a PGN comment.
    fn add_comment(&mut self, text: &str) {
        let mut rest = text;
        let mut plain = std::mem::take(&mut self.comment);
        while let Some(start) = rest.find("[%") {
            let Some(length) = rest[start..].find(']') else {
                break;
            };
            plain.push(' ');
            plain.push_str(&rest[..start]);
            self.commands.push(one_line(&rest[start..=start + length]));
            rest = &rest[start + length + 1..];
        }
        plain.push(' ');
        plain.push_str(rest);
        self.comment = one_line(&plain);
    }

    fn has_words(&self) -> bool {
        !self.comment.is_empty() || !self.commands.is_empty()
    }
}

/// Text on one line, with single spaces, that can stand in a PGN comment.
fn one_line(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    // PGN has no way to write a closing brace in a comment.
    words.join(" ").replace('{', "(").replace('}', ")")
}

/// A game's tags, moves, side lines and comments. Every move in it is legal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameTree {
    /// Tag pairs in the order they are written. `FEN`, `SetUp` and `Result` are not among them.
    pub tags: Vec<(String, String)>,
    result: Option<&'static str>,
    /// By [`MoveId`]. A deleted move leaves its place empty, so that the others keep theirs.
    moves: Vec<Option<TreeMove>>,
}

/// A game or a position that was read from a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loaded {
    /// The game.
    pub tree: GameTree,
    /// Whether a side line ends early or is missing, because of a move that can't be read or isn't legal. Other
    /// programs write some there that no rule knows, such as passing.
    pub has_cut_lines: bool,
}

impl Default for GameTree {
    fn default() -> Self {
        Self::at(&Chess::default())
    }
}

impl GameTree {
    fn at(start: &Chess) -> Self {
        Self {
            tags: Vec::new(),
            result: None,
            moves: vec![Some(TreeMove::new(
                None,
                start,
                String::new(),
                String::new(),
            ))],
        }
    }

    /// A tree without moves that starts from this position.
    ///
    /// # Errors
    /// Fails if the FEN is not a legal position.
    pub fn from_fen(fen: &str) -> Result<Self, CoreError> {
        Ok(Self::at(&parse_position(fen)?))
    }

    /// Reads one game in PGN, with its side lines and comments.
    ///
    /// # Errors
    /// Fails if the text holds no game or more than one, isn't standard chess, or has a move in its main line that can't
    /// be read or isn't legal.
    pub fn from_pgn(text: &str) -> Result<Loaded, CoreError> {
        let game = only_game(text)?;
        // The same checks as for an import, so that what opens here can also be stored.
        game.parse()?;
        Reader::read(game.text.as_ref().map_err(Clone::clone)?)
    }

    /// Reads a position in FEN or one game in PGN, whichever the text is.
    ///
    /// # Errors
    /// Fails if it is neither, and as [`Self::from_fen`] and [`Self::from_pgn`] do.
    pub fn from_text(text: &str) -> Result<Loaded, CoreError> {
        let text = text.trim();
        if is_like_fen(text) {
            Ok(Loaded {
                tree: Self::from_fen(text)?,
                has_cut_lines: false,
            })
        } else {
            Self::from_pgn(text)
        }
    }

    /// Everything in the tree, with each move after the one before it and the side lines after the main line.
    pub fn moves(&self) -> impl Iterator<Item = (MoveId, &TreeMove)> {
        let mut open = vec![MoveId::START];
        std::iter::from_fn(move || {
            let id = open.pop()?;
            let found = self.get(id).ok()?;
            open.extend(found.children.iter().rev());
            Some((id, found))
        })
    }

    /// One move.
    ///
    /// # Errors
    /// Fails if it isn't in the tree.
    pub fn get(&self, id: MoveId) -> Result<&TreeMove, CoreError> {
        self.moves
            .get(id.index())
            .and_then(Option::as_ref)
            .ok_or(CoreError::NoSuchMove)
    }

    fn get_mut(&mut self, id: MoveId) -> Result<&mut TreeMove, CoreError> {
        self.moves
            .get_mut(id.index())
            .and_then(Option::as_mut)
            .ok_or(CoreError::NoSuchMove)
    }

    /// The start position, as FEN.
    pub fn start_fen(&self) -> &str {
        // The start position can't be deleted.
        self.get(MoveId::START)
            .map_or(STARTING_FEN, |start| &start.fen)
    }

    /// Plays a move (UCI or SAN) after `at`. If it is there already, that one is returned. Otherwise it becomes the
    /// last side line, or the main line if nothing was played from there yet.
    ///
    /// # Errors
    /// Fails if `at` isn't in the tree or the move isn't legal there.
    pub fn play(&mut self, at: MoveId, mv: &str) -> Result<MoveId, CoreError> {
        let mut pos = parse_position(&self.get(at)?.fen)?;
        let m = resolve_move(&pos, mv)?;
        self.add(at, &mut pos, m)
    }

    /// Plays a legal move in `pos`, which is the position after `at`.
    fn add(&mut self, at: MoveId, pos: &mut Chess, m: shakmaty::Move) -> Result<MoveId, CoreError> {
        let uci = UciMove::from_move(m, CastlingMode::Standard).to_string();
        let san = SanPlus::from_move_and_play_unchecked(pos, m).to_string();
        for &child in &self.get(at)?.children {
            if self.get(child)?.uci == uci {
                return Ok(child);
            }
        }
        let id = MoveId(u32::try_from(self.moves.len()).map_err(|_| damaged("it is too long"))?);
        self.moves
            .push(Some(TreeMove::new(Some(at), pos, san, uci)));
        self.get_mut(at)?.children.push(id);
        Ok(id)
    }

    /// The moves from the start to `id`, in UCI notation.
    ///
    /// # Errors
    /// Fails if `id` isn't in the tree.
    pub fn line_to(&self, id: MoveId) -> Result<Vec<String>, CoreError> {
        let mut line = Vec::new();
        let mut next = self.get(id)?;
        while let Some(parent) = next.parent {
            line.push(next.uci.clone());
            next = self.get(parent)?;
        }
        line.reverse();
        Ok(line)
    }

    /// The move that these moves in UCI notation lead to from the start, as [`Self::line_to`] gives them. It ends where
    /// the tree doesn't have the next one.
    pub fn follow(&self, line: &[String]) -> MoveId {
        line.iter()
            .try_fold(MoveId::START, |at, uci| {
                let children = self.get(at).map_err(|_| at)?.children.iter().copied();
                let mut found = children.filter(|&id| self.get(id).is_ok_and(|mv| mv.uci == *uci));
                found.next().ok_or(at)
            })
            .unwrap_or_else(|last| last)
    }

    /// The start position and the moves of the main line.
    pub fn main_line(&self) -> Vec<MoveId> {
        let mut line = vec![MoveId::START];
        while let Some(&last) = line.last()
            && let Ok(at) = self.get(last)
            && let Some(&next) = at.children.first()
        {
            line.push(next);
        }
        line
    }

    /// Moves the side line that `id` is in up by one place. The innermost one counts. Returns whether there was one.
    ///
    /// # Errors
    /// Fails if `id` isn't in the tree.
    pub fn promote(&mut self, id: MoveId) -> Result<bool, CoreError> {
        let mut at = id;
        while let Some(parent) = self.get(at)?.parent {
            let siblings = &mut self.get_mut(parent)?.children;
            if let Some(place @ 1..) = siblings.iter().position(|&sibling| sibling == at) {
                siblings.swap(place - 1, place);
                return Ok(true);
            }
            at = parent;
        }
        Ok(false)
    }

    /// Makes the line that leads to `id` the main line.
    ///
    /// # Errors
    /// Fails if `id` isn't in the tree.
    pub fn make_main_line(&mut self, id: MoveId) -> Result<(), CoreError> {
        let mut at = id;
        while let Some(parent) = self.get(at)?.parent {
            let siblings = &mut self.get_mut(parent)?.children;
            siblings.retain(|&sibling| sibling != at);
            siblings.insert(0, at);
            at = parent;
        }
        Ok(())
    }

    /// Deletes a move and everything after it. Returns the move before it.
    ///
    /// # Errors
    /// Fails if `id` isn't in the tree, or is the start position.
    pub fn delete(&mut self, id: MoveId) -> Result<MoveId, CoreError> {
        let parent = self.get(id)?.parent.ok_or(CoreError::NoSuchMove)?;
        self.get_mut(parent)?.children.retain(|&child| child != id);
        let mut open = vec![id];
        while let Some(id) = open.pop() {
            if let Some(gone) = self.moves.get_mut(id.index()).and_then(Option::take) {
                open.extend(gone.children);
            }
        }
        Ok(parent)
    }

    /// Writes what is said about a move, in place of what was said before. An empty text removes it.
    ///
    /// # Errors
    /// Fails if `id` isn't in the tree.
    pub fn comment(&mut self, id: MoveId, text: &str) -> Result<(), CoreError> {
        let about = self.get_mut(id)?;
        about.comment.clear();
        // Goes through the same door as a comment from a file, so that it comes back from one unchanged.
        about.add_comment(text);
        Ok(())
    }

    /// Whether the game itself says its result, and [`Self::result`] doesn't follow from how the main line ends.
    pub fn says_result(&self) -> bool {
        self.result.is_some()
    }

    /// Forgets what the game says about its result. PGN always has one, also where it only follows from the moves.
    pub fn forget_result(&mut self) {
        self.result = None;
    }

    /// Judges a move by one of PGN's numeric codes, such as 4 for `??`, in the place of the judgement it had.
    ///
    /// # Errors
    /// Fails if `id` isn't in the tree.
    pub fn judge(&mut self, id: MoveId, glyph: u8) -> Result<(), CoreError> {
        let glyphs = &mut self.get_mut(id)?.glyphs;
        // The codes 1 to 6 judge the move. The others say something about the position.
        glyphs.retain(|glyph| !(1..=6).contains(glyph));
        glyphs.insert(0, glyph);
        Ok(())
    }

    /// Notes a command for other programs, such as `eval` with `0.35`, in the place of the one there was.
    ///
    /// # Errors
    /// Fails if `id` isn't in the tree.
    pub fn note(&mut self, id: MoveId, name: &str, value: &str) -> Result<(), CoreError> {
        let commands = &mut self.get_mut(id)?.commands;
        let start = format!("[%{name} ");
        commands.retain(|command| !command.starts_with(&start));
        commands.push(format!("{start}{value}]"));
        Ok(())
    }

    /// The result: what the game says, or how the main line ends.
    pub fn result(&self) -> &'static str {
        self.result.unwrap_or_else(|| {
            let last = self.main_line().last().copied().unwrap_or(MoveId::START);
            self.get(last)
                .and_then(|last| parse_position(&last.fen))
                .map_or("*", |pos| outcome_text(pos.outcome()))
        })
    }

    /// Whether the `Date` tag has at least a year in it.
    pub fn has_date(&self) -> bool {
        find_header(&self.tags, "Date")
            .is_some_and(|date| date.contains(|c: char| c.is_ascii_digit()))
    }

    /// Writes the `Date` tag, as in `2026.12.31`.
    pub fn set_date(&mut self, date: String) {
        self.set_tag("Date", date);
    }

    /// Writes a tag, in the place of the one there was. For the result there is [`Self::set_result`].
    pub fn set_tag(&mut self, name: &str, value: String) {
        let tag = (name.to_owned(), value);
        let mut tags = self.tags.iter_mut();
        match tags.find(|(before, _)| before.eq_ignore_ascii_case(name)) {
            Some(before) => *before = tag,
            None => self.tags.push(tag),
        }
    }

    /// Has the game say this result: `1-0`, `0-1`, `1/2-1/2` or `*`. Anything else is ignored.
    pub fn set_result(&mut self, result: &str) {
        let known = ["1-0", "0-1", "1/2-1/2", "*"];
        if let Some(result) = known.into_iter().find(|known| *known == result) {
            self.result = Some(result);
        }
    }

    /// The tree in PGN, and its main line as a game to store.
    ///
    /// # Errors
    /// Fails if the text is longer than a game can be.
    pub fn to_game(&self) -> Result<(String, ParsedGame), CoreError> {
        let pgn = self.to_pgn();
        let game = only_game(&pgn)?.parse()?;
        Ok((pgn, game))
    }

    /// The whole tree in PGN.
    pub fn to_pgn(&self) -> String {
        let mut pgn = String::new();
        // The seven tags that every game has come first, in the order that the standard gives.
        for (name, unknown) in [
            ("Event", "?"),
            ("Site", "?"),
            ("Date", "????.??.??"),
            ("Round", "?"),
            ("White", "?"),
            ("Black", "?"),
        ] {
            tag(
                &mut pgn,
                name,
                find_header(&self.tags, name).unwrap_or(unknown),
            );
        }
        tag(&mut pgn, "Result", self.result());
        if self.start_fen() != STARTING_FEN {
            tag(&mut pgn, "SetUp", "1");
            tag(&mut pgn, "FEN", self.start_fen());
        }
        for (name, value) in &self.tags {
            if !["Event", "Site", "Date", "Round", "White", "Black"]
                .iter()
                .any(|first| first.eq_ignore_ascii_case(name))
            {
                tag(&mut pgn, name, value);
            }
        }
        pgn.push('\n');
        let mut writer = Writer {
            tree: self,
            pgn,
            column: 0,
            is_after_bracket: true,
        };
        writer.write();
        writer.word(self.result());
        writer.pgn.push('\n');
        writer.pgn
    }
}

fn only_game(text: &str) -> Result<RawGame, CoreError> {
    let mut games = PgnGames::new(text.as_bytes());
    let game = games
        .next()
        .ok_or_else(|| damaged("there is no game in it"))?
        .map_err(|e| damaged(&e.to_string()))?;
    if games.next().is_some() {
        return Err(CoreError::SeveralGames);
    }
    Ok(game)
}

/// Whether the text begins with the pieces of a position, rank by rank. No PGN does.
fn is_like_fen(text: &str) -> bool {
    let board = text.split_whitespace().next().unwrap_or_default();
    board.matches('/').count() == 7
        && board
            .chars()
            .all(|c| matches!(c, '/' | '1'..='8') || shakmaty::Role::from_char(c).is_some())
}

fn tag(pgn: &mut String, name: &str, value: &str) {
    let value: String = value
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let value = value.replace('\\', "\\\\").replace('"', "\\\"");
    // Writing to a string can't fail.
    let _ = writeln!(pgn, "[{name} \"{value}\"]");
}

/// Writes the moves. Works through a list of what is left, so that side lines within side lines need no recursion.
struct Writer<'a> {
    tree: &'a GameTree,
    pgn: String,
    column: usize,
    is_after_bracket: bool,
}

enum Piece {
    /// A move with what is said about it. `true`: with its number, also for Black.
    Move(MoveId, bool),
    /// The moves after this one. `true`: something stands before them, so Black's move needs its number.
    After(MoveId, bool),
    Open,
    Close,
}

impl Writer<'_> {
    fn write(&mut self) {
        let has_words = self.about(MoveId::START);
        let mut left = vec![Piece::After(
            MoveId::START,
            has_words || self.pgn.is_empty(),
        )];
        while let Some(piece) = left.pop() {
            match piece {
                Piece::Open => {
                    self.word("(");
                    self.is_after_bracket = true;
                }
                Piece::Close => {
                    self.pgn.push(')');
                    self.column += 1;
                }
                Piece::Move(id, is_numbered) => {
                    self.mv(id, is_numbered);
                }
                Piece::After(id, is_numbered) => {
                    let Ok(at) = self.tree.get(id) else { continue };
                    let Some((&main, side_lines)) = at.children.split_first() else {
                        continue;
                    };
                    let is_first = id == MoveId::START;
                    let has_words = self.mv(main, is_numbered || is_first);
                    left.push(Piece::After(main, has_words || !side_lines.is_empty()));
                    for &side_line in side_lines.iter().rev() {
                        left.push(Piece::Close);
                        left.push(Piece::After(side_line, self.has_words(side_line)));
                        left.push(Piece::Move(side_line, true));
                        left.push(Piece::Open);
                    }
                }
            }
        }
    }

    fn has_words(&self, id: MoveId) -> bool {
        self.tree.get(id).is_ok_and(TreeMove::has_words)
    }

    /// Writes a move and what is said about it. Returns whether anything is.
    fn mv(&mut self, id: MoveId, is_numbered: bool) -> bool {
        let Some((at, before)) = self.tree.get(id).ok().and_then(|at| {
            let before = self.tree.get(at.parent?).ok()?;
            Some((at, before))
        }) else {
            return false;
        };
        let is_white = before.fen.contains(" w ");
        let number = before.fen.rsplit(' ').next().unwrap_or("1");
        let san = &at.san;
        if is_white {
            self.word(&format!("{number}. {san}"));
        } else if is_numbered {
            self.word(&format!("{number}... {san}"));
        } else {
            self.word(san);
        }
        for glyph in &at.glyphs {
            self.word(&format!("${glyph}"));
        }
        self.about(id)
    }

    fn about(&mut self, id: MoveId) -> bool {
        let Ok(at) = self.tree.get(id) else {
            return false;
        };
        if at.has_words() {
            let words: Vec<&str> = at
                .commands
                .iter()
                .chain((!at.comment.is_empty()).then_some(&at.comment))
                .map(String::as_str)
                .collect();
            // In one piece: a line that begins with `%` or a tag in the middle of a comment would confuse a reader.
            self.word(&format!("{{ {} }}", words.join(" ")));
        }
        at.has_words()
    }

    fn word(&mut self, word: &str) {
        let length = word.chars().count();
        if self.is_after_bracket {
            self.is_after_bracket = false;
        } else if self.column + 1 + length > LINE_WIDTH {
            self.pgn.push('\n');
            self.column = 0;
        } else {
            self.pgn.push(' ');
            self.column += 1;
        }
        self.pgn.push_str(word);
        self.column += length;
    }
}

/// Builds a tree while a game is read.
struct Reader {
    tree: GameTree,
    /// The last move read, and the position after it.
    at: MoveId,
    pos: Chess,
    /// Where the lines around the current side line go on.
    outer: Vec<(MoveId, Chess)>,
    /// What a side line says before its first move. It is about that move.
    ahead: Vec<String>,
    /// While the rest of a side line is left out: how many side lines are open in it.
    skipping: Option<usize>,
    has_cut_lines: bool,
}

impl Reader {
    /// `text` is a game that [`crate::ParsedGame`] was read from, so its main line is known to be fine.
    fn read(text: &str) -> Result<Loaded, CoreError> {
        let mut tags = Vec::new();
        let mut reader: Option<Self> = None;
        for token in Lexer::new(text.as_bytes()) {
            if let Token::Tag { name, value } = token {
                tags.push((text_of(name), unescape(&text_of(value))));
                continue;
            }
            let reader = match &mut reader {
                Some(reader) => reader,
                None => reader.insert(Self::start(&tags)?),
            };
            reader.token(token)?;
        }
        let reader = match reader {
            Some(reader) => reader,
            None => Self::start(&tags)?,
        };
        let Self {
            mut tree,
            has_cut_lines,
            ..
        } = reader;
        if tree.result.is_none()
            && let Some(result) = find_header(&tags, "Result")
            && let Word::Result(result) = Word::read(result.trim().as_bytes())
            && result != "*"
        {
            tree.result = Some(result);
        }
        tags.retain(|(name, _)| {
            !["FEN", "SetUp", "Result"]
                .iter()
                .any(|own| own.eq_ignore_ascii_case(name))
        });
        tree.tags = tags;
        Ok(Loaded {
            tree,
            has_cut_lines,
        })
    }

    fn start(tags: &[(String, String)]) -> Result<Self, CoreError> {
        if let Some(variant) = find_header(tags, "Variant")
            && !is_standard_chess(variant)
        {
            return Err(CoreError::UnsupportedVariant(variant.to_owned()));
        }
        let pos = parse_position(find_header(tags, "FEN").unwrap_or(STARTING_FEN))?;
        Ok(Self {
            tree: GameTree::at(&pos),
            at: MoveId::START,
            pos,
            outer: Vec::new(),
            ahead: Vec::new(),
            skipping: None,
            has_cut_lines: false,
        })
    }

    /// Whether nothing was played yet in the side line that is being read.
    fn is_before_side_line(&self) -> bool {
        self.outer.last().is_some_and(|(replaced, _)| {
            self.tree
                .get(*replaced)
                .is_ok_and(|replaced| replaced.parent == Some(self.at))
        })
    }

    /// Leaves out the rest of the side line.
    fn cut(&mut self) {
        self.skipping = Some(0);
        self.has_cut_lines = true;
    }

    fn token(&mut self, token: Token<'_>) -> Result<(), CoreError> {
        if let Some(open) = self.skipping {
            self.skipping = match token {
                Token::VariationStart => Some(open + 1),
                Token::VariationEnd => open.checked_sub(1),
                Token::Word(_) | Token::Comment(_) | Token::Glyph(_) => Some(open),
                Token::OpenComment | Token::StrayClose | Token::Tag { .. } => None,
            };
            if self.skipping.is_some() {
                return Ok(());
            }
        }
        match token {
            Token::Word(word) => self.word(word)?,
            Token::Comment(text) if self.is_before_side_line() => self.ahead.push(text_of(text)),
            Token::Comment(text) => self.tree.get_mut(self.at)?.add_comment(&text_of(text)),
            Token::Glyph(_) if self.is_before_side_line() => {}
            Token::Glyph(code) => {
                let glyphs = &mut self.tree.get_mut(self.at)?.glyphs;
                // `$0` says nothing.
                if self.at != MoveId::START && code != 0 && !glyphs.contains(&code) {
                    glyphs.push(code);
                }
            }
            // A side line replaces the last move, so it starts before it.
            Token::VariationStart => {
                let replaced = (self.at, self.pos.clone());
                // Before the first move there is nothing to replace.
                match self.tree.get(self.at)?.parent {
                    Some(before) if !self.is_before_side_line() => {
                        self.pos = parse_position(&self.tree.get(before)?.fen)?;
                        self.at = before;
                    }
                    _ => self.cut(),
                }
                self.outer.push(replaced);
            }
            Token::VariationEnd => {
                self.ahead.clear();
                if let Some((at, pos)) = self.outer.pop() {
                    (self.at, self.pos) = (at, pos);
                }
            }
            Token::OpenComment | Token::StrayClose | Token::Tag { .. } => {
                return Err(damaged("a comment has no beginning or no end"));
            }
        }
        Ok(())
    }

    fn word(&mut self, word: &[u8]) -> Result<(), CoreError> {
        match Word::read(word) {
            Word::Move(san) => match san.san.to_move(&self.pos) {
                Ok(m) => {
                    self.at = self.tree.add(self.at, &mut self.pos, m)?;
                    let about = self.tree.get_mut(self.at)?;
                    for text in self.ahead.drain(..) {
                        about.add_comment(&text);
                    }
                }
                // Also `--`, how chess programs write that a side passes. What follows isn't about this position.
                Err(_) => self.misread(CoreError::IllegalMove {
                    mv: san.to_string(),
                    fen: to_fen(&self.pos),
                })?,
            },
            Word::Result("*") | Word::Nothing => {}
            Word::Result(result) => {
                if self.outer.is_empty() {
                    self.tree.result = Some(result);
                }
            }
            Word::Unreadable => self.misread(CoreError::InvalidMove(
                text_of(word).chars().take(20).collect(),
            ))?,
        }
        Ok(())
    }

    /// A side line that goes wrong is left out from there on. Without its main line, a game is nothing.
    fn misread(&mut self, error: CoreError) -> Result<(), CoreError> {
        if self.outer.is_empty() {
            return Err(error);
        }
        self.cut();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    fn sans(tree: &GameTree) -> Vec<&str> {
        tree.moves().skip(1).map(|(_, m)| m.san.as_str()).collect()
    }

    const ANNOTATED: &str = r#"[Event "Club \"A\""]
[White "Ann"]
[Black "Ben"]
[Result "1-0"]
[ECO "C20"]

{ Before the game } 1. e4 { [%clk 0:05:00] Best by test } 1... e5 $6 (1... c5 2. Nf3 (2. Nc3 $1) 2... d6) (1... e6)
2. Qh5?! Nc6 3. Bc4 Nf6?? 4. Qxf7# 1-0
"#;

    // Verifies: FR-ANA-03
    #[test]
    fn a_game_comes_with_its_side_lines_and_comments() {
        let tree = GameTree::from_pgn(ANNOTATED).unwrap().tree;
        let start = tree.get(MoveId::START).unwrap();
        assert_eq!(start.comment, "Before the game");
        let e4 = tree.get(start.children[0]).unwrap();
        assert_eq!(e4.comment, "Best by test");
        assert_eq!(e4.commands, ["[%clk 0:05:00]"]);
        let replies: Vec<_> = e4
            .children
            .iter()
            .map(|&id| tree.get(id).unwrap().san.as_str())
            .collect();
        assert_eq!(replies, ["e5", "c5", "e6"]);
        assert_eq!(tree.get(e4.children[0]).unwrap().glyphs, [6]);
        assert_eq!(
            sans(&tree),
            [
                "e4", "e5", "Qh5", "Nc6", "Bc4", "Nf6", "Qxf7#", "c5", "Nf3", "d6", "Nc3", "e6"
            ]
        );
        assert_eq!(tree.result(), "1-0");

        let pgn = tree.to_pgn();
        assert_eq!(GameTree::from_pgn(&pgn).unwrap().tree.to_pgn(), pgn);
        assert!(pgn.contains("[Event \"Club \\\"A\\\"\"]"));
        let moves = "{ Before the game } 1. e4 { [%clk 0:05:00] Best by test } 1... e5 $6 (1... c5\n\
            2. Nf3 (2. Nc3 $1) 2... d6) (1... e6) 2. Qh5 $6 Nc6 3. Bc4 Nf6 $4 4. Qxf7# 1-0\n";
        assert!(pgn.ends_with(moves), "{pgn}");
    }

    // Verifies: FR-ANA-03
    #[test]
    fn side_lines_are_promoted_and_deleted() {
        let mut tree = GameTree::default();
        let e4 = tree.play(MoveId::START, "e4").unwrap();
        let d4 = tree.play(MoveId::START, "d4").unwrap();
        let c4 = tree.play(MoveId::START, "c4").unwrap();
        let reply = tree.play(c4, "e7e5").unwrap();
        let again = tree.play(MoveId::START, "d2d4").unwrap();
        assert_eq!(again, d4, "no move twice");
        let order = |tree: &GameTree| tree.get(MoveId::START).unwrap().children.clone();

        assert!(tree.promote(reply).unwrap());
        assert_eq!(order(&tree), [e4, c4, d4]);
        assert!(tree.promote(c4).unwrap());
        assert!(!tree.promote(c4).unwrap());
        assert_eq!(order(&tree), [c4, e4, d4]);
        tree.make_main_line(d4).unwrap();
        assert_eq!(order(&tree), [d4, c4, e4]);
        assert_eq!(tree.line_to(reply).unwrap(), ["c2c4", "e7e5"]);

        assert_eq!(tree.delete(c4).unwrap(), MoveId::START);
        assert_eq!(order(&tree), [d4, e4]);
        assert_eq!(tree.get(reply), Err(CoreError::NoSuchMove));
        assert!(tree.delete(MoveId::START).is_err());
        assert!(tree.play(reply, "e4").is_err());
    }

    #[test]
    fn a_game_from_a_position_with_black_to_move_keeps_its_numbers() {
        let fen = "4k3/8/8/8/8/8/4P3/4K3 b - - 3 40";
        let mut tree = GameTree::from_fen(fen).unwrap();
        let kd7 = tree.play(MoveId::START, "Kd7").unwrap();
        tree.play(kd7, "e4").unwrap();
        let pgn = tree.to_pgn();
        assert!(pgn.contains(&format!("[SetUp \"1\"]\n[FEN \"{fen}\"]\n")));
        assert!(pgn.ends_with("\n\n40... Kd7 41. e4 *\n"), "{pgn}");
        assert_eq!(GameTree::from_pgn(&pgn).unwrap().tree.start_fen(), fen);
    }

    #[test]
    fn what_cannot_be_read_is_refused() {
        for text in [
            "",
            "hello",
            "1. e4 e9 *",
            "1. e4 e5 (1... c5 *",
            "1. e4 e5 (1... e9 } ) *",
            "[White \"A\"]\n\n1. e4 *\n\n[White \"B\"]\n\n1. d4 *\n",
            "[Variant \"Atomic\"]\n\n1. e4 *\n",
        ] {
            assert!(GameTree::from_pgn(text).is_err(), "{text}");
        }
    }

    #[test]
    fn a_side_line_that_cannot_be_read_ends_there() {
        for (text, moves) in [
            ("1. e4 e5 (1... -- 2. d4 (2. f4) d5) 2. Nf3 *", "e4 e5 Nf3"),
            ("1. e4 e5 (1... c5 2. Z0 { ( } d6) 2. Nf3 *", "e4 e5 Nf3 c5"),
            (
                "1. e4 e5 (1... c5 2. Nf6 (2. d4 d5) (2. f4)) (1... e6) 2. Nf3 *",
                "e4 e5 Nf3 c5 e6",
            ),
            ("1. e4 (1. d4 e9) (1. c4) e5 *", "e4 e5 d4 c4"),
            ("(1. d4) 1. e4 *", "e4"),
        ] {
            let loaded = GameTree::from_pgn(text).unwrap();
            assert_eq!(sans(&loaded.tree).join(" "), moves, "{text}");
            assert!(loaded.has_cut_lines, "{text}");
        }
        assert!(!GameTree::from_pgn(ANNOTATED).unwrap().has_cut_lines);
    }

    // Verifies: FR-ANA-03
    #[test]
    fn a_comment_before_a_side_line_is_about_its_first_move() {
        let text =
            "1. e4 { Best } 1... e5 ({ Sharper } { [%cal Gc7c5] } 1... c5 { Yes }) ({ Nothing }) *";
        let tree = GameTree::from_pgn(text).unwrap().tree;
        let comments: Vec<_> = tree.moves().map(|(_, m)| m.comment.as_str()).collect();
        assert_eq!(comments, ["", "Best", "", "Sharper Yes"]);
    }

    #[test]
    fn glyphs_belong_to_the_move_before_them() {
        let text = "$3 1. e4 $0 $1 ! e5 ($2 1... c5 ?) *";
        let tree = GameTree::from_pgn(text).unwrap().tree;
        let glyphs: Vec<_> = tree.moves().map(|(_, m)| m.glyphs.as_slice()).collect();
        assert_eq!(glyphs, [&[] as &[u8], &[1], &[], &[2]]);
    }

    #[test]
    fn a_side_line_without_a_move_to_replace_is_left_out() {
        let loaded = GameTree::from_pgn("1. e4 e5 ((1. d4) 1... c5) 2. Nf3 *").unwrap();
        assert_eq!(sans(&loaded.tree), ["e4", "e5", "Nf3", "c5"]);
        assert!(loaded.has_cut_lines);
    }

    #[test]
    fn a_side_line_ends_where_a_side_passes() {
        // The move after two passes would be legal, but it is about another position.
        let loaded = GameTree::from_pgn("1. e4 e5 (1... c5 2. -- -- 3. Nf3) 2. Nc3 *").unwrap();
        assert_eq!(sans(&loaded.tree), ["e4", "e5", "Nc3", "c5"]);
        assert!(loaded.has_cut_lines);
    }

    // Verifies: FR-APP-11
    #[test]
    fn a_place_is_found_again_by_the_moves_to_it() {
        let tree = GameTree::from_pgn(ANNOTATED).unwrap().tree;
        for (id, _) in tree.moves() {
            assert_eq!(tree.follow(&tree.line_to(id).unwrap()), id);
        }

        // A line that the tree has only the beginning of ends there.
        let line = ["e2e4", "c7c5", "a2a3", "d7d6"].map(str::to_owned);
        let c5 = tree.follow(&line[..2]);
        assert_eq!(tree.get(c5).unwrap().san, "c5");
        assert_eq!(tree.follow(&line), c5);
    }

    // Verifies: FR-APP-11
    #[test]
    fn a_result_can_be_forgotten() {
        let mut tree = GameTree::from_pgn("[Result \"1-0\"]\n\n1. e4")
            .unwrap()
            .tree;
        assert!(tree.says_result());
        tree.forget_result();
        assert!(!tree.says_result());
        assert_eq!(tree.result(), "*");
    }

    #[test]
    fn the_result_is_what_the_game_says_or_how_it_ends() {
        let result = |text: &str| GameTree::from_pgn(text).unwrap().tree.result();
        assert_eq!(result("[Result \"1-0\"]\n\n1. e4"), "1-0");
        assert_eq!(result("[Result \"1/2-1/2\"]\n\n1. e4 *"), "1/2-1/2");
        assert_eq!(result("[Result \"*\"]\n\n1. e4 *"), "*");
        let mate = "[Result \"*\"]\n\n1. f3 e5 2. g4 Qh4# *";
        assert_eq!(result(mate), "0-1");
    }

    #[test]
    fn a_game_may_say_that_it_is_standard_chess() {
        let text = "[Variant \"Standard\"]\n\n1. e4 *";
        assert!(GameTree::from_pgn(text).is_ok());
    }

    // Verifies: FR-ANA-03
    #[test]
    fn a_comment_is_replaced_and_removed() {
        let mut tree = GameTree::from_pgn("1. e4 { Good } *").unwrap().tree;
        let e4 = tree.get(MoveId::START).unwrap().children[0];
        tree.comment(e4, " Best {by}\n test ").unwrap();
        assert_eq!(tree.get(e4).unwrap().comment, "Best (by) test");
        tree.comment(e4, "").unwrap();
        assert_eq!(tree.get(e4).unwrap().comment, "");
        assert_eq!(tree.comment(MoveId(9), "?"), Err(CoreError::NoSuchMove));
    }

    #[test]
    fn the_date_is_known_by_its_digits_and_written_once() {
        let mut tree = GameTree::from_pgn("[date \"????.??.??\"]\n[White \"Ann\"]\n\n1. e4 *")
            .unwrap()
            .tree;
        assert!(!tree.has_date());
        tree.set_date("2026.12.31".to_owned());
        assert!(tree.has_date());
        let tags: Vec<_> = tree
            .tags
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
            .collect();
        assert_eq!(tags, [("Date", "2026.12.31"), ("White", "Ann")]);
        assert!(!GameTree::default().has_date());
    }

    #[test]
    fn tags_and_the_result_can_be_completed() {
        let mut tree = GameTree::from_pgn("1. e4 *").unwrap().tree;
        tree.set_tag("WhiteElo", "1500".to_owned());
        tree.set_result("0-1");
        tree.set_result("won");
        let pgn = tree.to_pgn();
        assert!(pgn.contains("[WhiteElo \"1500\"]\n"), "{pgn}");
        assert!(pgn.contains("[Result \"0-1\"]\n"), "{pgn}");
        assert!(pgn.ends_with("1. e4 0-1\n"), "{pgn}");
    }

    #[test]
    fn black_has_a_number_only_after_something_else() {
        let text = "1. e4 (1. d4 d5) (1. c4 { English } 1... e5) *";
        let pgn = GameTree::from_pgn(text).unwrap().tree.to_pgn();
        assert!(pgn.ends_with(&format!("\n\n{text}\n")), "{pgn}");
    }

    #[test]
    fn lines_are_filled_and_then_broken() {
        // The comment pushes what follows over the end of the line, one place at a time.
        for length in 1..=LINE_WIDTH {
            let comment = format!("{{ {} }}", "x".repeat(length));
            let text = format!("1. e4 {comment} 1... e5 (1... c5) 2. Nf3 Nc6 *");
            let pgn = GameTree::from_pgn(&text).unwrap().tree.to_pgn();
            let moves = pgn.split_once("\n\n").unwrap().1;

            let mut expected = "1. e4".to_owned();
            for word in [&comment, "1... e5", "(1... c5)", "2. Nf3", "Nc6", "*"] {
                let line = expected.rsplit('\n').next().unwrap().len();
                // A bracket stays with the move after it, so only the bracket has to fit.
                let least = if word.starts_with('(') { 1 } else { word.len() };
                expected.push(if line + 1 + least > LINE_WIDTH {
                    '\n'
                } else {
                    ' '
                });
                expected.push_str(word);
            }
            assert_eq!(moves, expected + "\n");
        }
    }

    #[test]
    fn deep_side_lines_do_not_overflow() {
        let mut text = "1. e4 ".to_owned();
        for _ in 0..20_000 {
            text.push_str("(1. d4 ");
        }
        text.push_str(&")".repeat(20_000));
        text.push_str(" *");
        let tree = GameTree::from_pgn(&text).unwrap().tree;
        assert_eq!(sans(&tree), ["e4", "d4"]);
    }

    /// What a player can do to a tree. Numbers pick a move from what is there.
    #[derive(Debug, Clone)]
    enum Change {
        Play(usize, usize),
        Promote(usize),
        MakeMainLine(usize),
        Delete(usize),
        Comment(usize, String),
    }

    fn change() -> impl Strategy<Value = Change> {
        prop_oneof![
            8 => (any::<usize>(), any::<usize>()).prop_map(|(at, mv)| Change::Play(at, mv)),
            1 => any::<usize>().prop_map(Change::Promote),
            1 => any::<usize>().prop_map(Change::MakeMainLine),
            1 => any::<usize>().prop_map(Change::Delete),
            2 => (any::<usize>(), "\\PC{0,40}|[ -~\\n]{0,40}")
                .prop_map(|(at, text)| Change::Comment(at, text)),
        ]
    }

    /// The tree without the numbers of its moves, which a file doesn't keep.
    fn content(tree: &GameTree) -> Vec<TreeMove> {
        let order: Vec<MoveId> = tree.moves().map(|(id, _)| id).collect();
        let place = |id: &MoveId| {
            let place = order.iter().position(|other| other == id).unwrap();
            MoveId(u32::try_from(place).unwrap())
        };
        tree.moves()
            .map(|(_, m)| TreeMove {
                parent: m.parent.as_ref().map(place),
                children: m.children.iter().map(place).collect(),
                ..m.clone()
            })
            .collect()
    }

    // Verifies: FR-ANA-04
    #[test]
    fn a_text_is_a_position_or_a_game() {
        let fen = "4k3/8/8/8/8/8/4P3/4K3 b - - 0 9";
        let tree = GameTree::from_text(&format!("\n {fen}\n")).unwrap().tree;
        assert_eq!(tree.start_fen(), fen);
        // Some programs leave the counters out.
        assert!(GameTree::from_text("4k3/8/8/8/8/8/4P3/4K3 b - -").is_ok());
        assert_eq!(
            GameTree::from_text("1. e4 e5")
                .unwrap()
                .tree
                .moves()
                .count(),
            3
        );
        assert!(matches!(
            GameTree::from_text("4k3/8/8/8/8/8/4P3/4KK2 w - - 0 1"),
            Err(CoreError::IllegalPosition(_))
        ));
        assert_eq!(
            GameTree::from_text("1. e4 1-0\n\n1. d4 0-1"),
            Err(CoreError::SeveralGames)
        );
        // All of these letters and digits can stand in a FEN.
        let without_numbers = GameTree::from_text("b4 b5").unwrap().tree;
        assert_eq!(sans(&without_numbers), ["b4", "b5"]);
        assert!(GameTree::from_text("Good morning").is_err());
        assert!(GameTree::from_text("").is_err());
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(64))]

        // Verifies: FR-ANA-03
        #[test]
        fn any_tree_comes_back_from_pgn(changes in proptest::collection::vec(change(), 0..80), tag in "\\PC{0,20}") {
            let mut tree = GameTree {
                tags: vec![("Annotator".to_owned(), tag)],
                ..GameTree::default()
            };
            for change in changes {
                let ids: Vec<MoveId> = tree.moves().map(|(id, _)| id).collect();
                let pick = |n: usize| ids[n % ids.len()];
                match change {
                    Change::Play(at, mv) => {
                        let at = pick(at);
                        let moves = crate::legal_moves(&tree.get(at).unwrap().fen).unwrap();
                        if !moves.is_empty() {
                            tree.play(at, &moves[mv % moves.len()].uci).unwrap();
                        }
                    }
                    Change::Promote(at) => { tree.promote(pick(at)).unwrap(); }
                    Change::MakeMainLine(at) => tree.make_main_line(pick(at)).unwrap(),
                    Change::Delete(at) => { let _ = tree.delete(pick(at)); }
                    Change::Comment(at, text) => tree.comment(pick(at), &text).unwrap(),
                }
            }
            let read = GameTree::from_pgn(&tree.to_pgn()).unwrap().tree;
            prop_assert_eq!(content(&read), content(&tree));
            prop_assert_eq!(&read.tags.last(), &tree.tags.last());
        }
    }

    // Verifies: FR-REV-20
    #[test]
    fn a_judgement_replaces_the_one_before() {
        let mut tree = GameTree::from_text("1. e4 $1 $14 e5 *").unwrap().tree;
        let e4 = tree.main_line()[1];
        tree.judge(e4, 4).unwrap();
        assert_eq!(tree.get(e4).unwrap().glyphs, [4, 14]);
        tree.judge(e4, 6).unwrap();
        assert_eq!(tree.get(e4).unwrap().glyphs, [6, 14]);
        let gone = tree.main_line()[2];
        tree.delete(gone).unwrap();
        assert!(tree.judge(gone, 4).is_err());
    }

    // Verifies: FR-REV-20
    #[test]
    fn a_command_replaces_the_one_of_its_name() {
        let text = "1. e4 { [%clk 0:05:00] [%eval 0.10] } *";
        let mut tree = GameTree::from_text(text).unwrap().tree;
        let e4 = tree.main_line()[1];
        tree.note(e4, "eval", "0.35").unwrap();
        assert_eq!(
            tree.get(e4).unwrap().commands,
            ["[%clk 0:05:00]", "[%eval 0.35]"]
        );
    }
}
