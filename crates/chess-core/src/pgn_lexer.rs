//! Splits PGN text into tokens. Cutting a file into games and reading one game both use it, so the two always
//! agree on what the text says.

use std::borrow::Cow;

use shakmaty::{
    CastlingSide,
    san::{San, SanPlus, Suffix},
};

/// The byte order mark that some programs put at the start of a UTF-8 file.
pub(crate) const BYTE_ORDER_MARK: &[u8] = b"\xef\xbb\xbf";

const BYTE_ORDER_MARK_START: u8 = BYTE_ORDER_MARK[0];

/// A piece of PGN text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Token<'a> {
    /// A tag pair at the start of a line. The value still has its backslash escapes.
    Tag { name: &'a [u8], value: &'a [u8] },
    /// The text between `{` and `}`, or after `;`.
    Comment(&'a [u8]),
    /// A `{` without a `}` in the text the lexer was given.
    OpenComment,
    /// A `}` outside a comment.
    StrayClose,
    /// `(`
    VariationStart,
    /// `)`
    VariationEnd,
    /// A judgement of the move before it: a numeric code such as `$1`, or signs such as `!?`.
    Glyph(u8),
    /// Anything else up to a space or a sign that ends it. [`Word::read`] says what it means.
    Word(&'a [u8]),
}

/// The tokens of `text`, which starts at the beginning of a line.
#[derive(Debug, Clone)]
pub(crate) struct Lexer<'a> {
    rest: &'a [u8],
    /// Only spaces and tags stand between here and the start of the line.
    line_start: bool,
}

impl<'a> Lexer<'a> {
    pub(crate) fn new(text: &'a [u8]) -> Self {
        let mut lexer = Self {
            rest: text,
            line_start: true,
        };
        lexer.skip_escaped_line();
        lexer
    }

    /// Continues `text` in the middle of a line, such as after a comment from an earlier line.
    pub(crate) fn mid_line(text: &'a [u8]) -> Self {
        Self {
            rest: text,
            line_start: false,
        }
    }

    /// A line that starts with a percent sign is not part of the game.
    fn skip_escaped_line(&mut self) {
        if self.rest.first() == Some(&b'%') {
            self.cut_until(|b| b == b'\n');
        }
    }

    /// If a complete tag such as `[Event "x"]` comes next, how many bytes there are from it to the end.
    pub(crate) fn bytes_from_whole_tag(&self) -> Option<usize> {
        let mut rest = self.rest.trim_ascii_start();
        rest = rest.strip_prefix(BYTE_ORDER_MARK).unwrap_or(rest);
        is_whole_tag(rest).then_some(rest.len())
    }

    /// Takes the first `n` bytes and drops `skip` more.
    fn cut(&mut self, n: usize, skip: usize) -> &'a [u8] {
        let (taken, rest) = self.rest.split_at(n);
        self.rest = rest.get(skip..).unwrap_or_default();
        taken
    }

    /// Takes everything before the first byte that `stop` accepts, or the whole rest.
    fn cut_until(&mut self, stop: impl Fn(u8) -> bool) -> &'a [u8] {
        let n = self.rest.iter().position(|&b| stop(b));
        self.cut(n.unwrap_or(self.rest.len()), 0)
    }

    /// Takes everything before the next quote without a backslash, or the rest of the line.
    fn quoted(&mut self) -> &'a [u8] {
        let mut escaped = false;
        let end = self.rest.iter().position(|&b| {
            let ends = b == b'\n' || (b == b'"' && !escaped);
            escaped = b == b'\\' && !escaped;
            ends
        });
        self.cut(end.unwrap_or(self.rest.len()), 0)
    }

    /// Reads a tag if one starts here. A quote or bracket missing at the end of the line is forgiven.
    fn tag(&mut self) -> Option<Token<'a>> {
        let mut after = self.clone();
        after.cut(0, 1);
        after.cut_until(|b| !matches!(b, b' ' | b'\t'));
        let name = after.cut_until(|b| !b.is_ascii_alphanumeric() && b != b'_');
        if name.is_empty() {
            return None;
        }
        after.cut_until(|b| !matches!(b, b' ' | b'\t'));
        let value = if after.rest.first() == Some(&b'"') {
            after.cut(0, 1);
            let value = after.quoted();
            if after.rest.first() == Some(&b'"') {
                after.cut_until(|b| matches!(b, b']' | b'\n'));
                value
            } else {
                let value = value.trim_ascii_end();
                value.strip_suffix(b"]").unwrap_or(value)
            }
        } else {
            after
                .cut_until(|b| matches!(b, b']' | b'\n'))
                .trim_ascii_end()
        };
        if after.rest.first() == Some(&b']') {
            after.cut(0, 1);
        }
        *self = after;
        Some(Token::Tag { name, value })
    }
}

impl<'a> Iterator for Lexer<'a> {
    type Item = Token<'a>;

    fn next(&mut self) -> Option<Token<'a>> {
        loop {
            let first = *self.rest.first()?;
            let line_start = self.line_start;
            if self.rest.starts_with(BYTE_ORDER_MARK) {
                self.cut(0, BYTE_ORDER_MARK.len());
                continue;
            }
            match first {
                b'\n' => {
                    self.cut(0, 1);
                    self.line_start = true;
                    self.skip_escaped_line();
                    continue;
                }
                b if b.is_ascii_whitespace() => {
                    self.cut(0, 1);
                    continue;
                }
                b'[' if line_start => {
                    if let Some(tag) = self.tag() {
                        return Some(tag);
                    }
                }
                _ => {}
            }
            self.line_start = false;
            return Some(match first {
                b'{' => {
                    self.cut(0, 1);
                    if let Some(end) = self.rest.iter().position(|&b| b == b'}') {
                        Token::Comment(self.cut(end, 1))
                    } else {
                        self.rest = &[];
                        Token::OpenComment
                    }
                }
                b';' => {
                    self.cut(0, 1);
                    Token::Comment(self.cut_until(|b| b == b'\n'))
                }
                b'}' => {
                    self.cut(0, 1);
                    Token::StrayClose
                }
                b'(' => {
                    self.cut(0, 1);
                    Token::VariationStart
                }
                b')' => {
                    self.cut(0, 1);
                    Token::VariationEnd
                }
                b'*' => Token::Word(self.cut(1, 0)),
                b'!' | b'?' => match self.cut_until(|b| !matches!(b, b'!' | b'?')) {
                    b"!" => Token::Glyph(1),
                    b"?" => Token::Glyph(2),
                    b"!!" => Token::Glyph(3),
                    b"??" => Token::Glyph(4),
                    b"!?" => Token::Glyph(5),
                    b"?!" => Token::Glyph(6),
                    _ => continue,
                },
                b'$' => {
                    self.cut(0, 1);
                    let code = self.cut_until(|b| !b.is_ascii_digit());
                    match std::str::from_utf8(code)
                        .ok()
                        .and_then(|code| code.parse().ok())
                    {
                        Some(code) => Token::Glyph(code),
                        None => continue,
                    }
                }
                _ => {
                    // The first byte is always taken, also when it would end another word.
                    let more = self.rest[1..].iter().position(|&b| ends_word(b));
                    Token::Word(self.cut(more.map_or(self.rest.len(), |n| n + 1), 0))
                }
            });
        }
    }
}

/// Whether `text` starts with a tag that has quotes and a closing bracket, with nothing left to guess. Gives up at
/// the first byte that doesn't fit, so asking at every result in a long line stays cheap.
pub(crate) fn is_whole_tag(text: &[u8]) -> bool {
    let Some(rest) = text.strip_prefix(b"[") else {
        return false;
    };
    let mut rest = Lexer::mid_line(rest);
    let is_space = |b| matches!(b, b' ' | b'\t');
    rest.cut_until(|b| !is_space(b));
    let name = rest.cut_until(|b| !b.is_ascii_alphanumeric() && b != b'_');
    rest.cut_until(|b| !is_space(b));
    if name.is_empty() || rest.rest.first() != Some(&b'"') {
        return false;
    }
    rest.cut(0, 1);
    rest.quoted();
    if rest.rest.first() != Some(&b'"') {
        return false;
    }
    rest.cut(0, 1);
    rest.cut_until(|b| !is_space(b));
    rest.rest.first() == Some(&b']')
}

fn ends_word(b: u8) -> bool {
    b.is_ascii_whitespace()
        || matches!(
            b,
            b'{' | b'}'
                | b'('
                | b')'
                | b';'
                | b'!'
                | b'?'
                | b'$'
                | b'*'
                | b'['
                | BYTE_ORDER_MARK_START
        )
}

/// What a [`Token::Word`] means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Word {
    /// A move, with or without its number.
    Move(SanPlus),
    /// `1-0`, `0-1`, `1/2-1/2` or `*`.
    Result(&'static str),
    /// A move number, `e.p.` or a sign without letters or digits, such as `+-`.
    Nothing,
    /// None of these: the text is damaged.
    Unreadable,
}

impl Word {
    pub(crate) fn read(word: &[u8]) -> Self {
        let word = plain(word);
        if let Some(known) = Self::result_or_move(&word) {
            return known;
        }
        let digits = word.iter().take_while(|b| b.is_ascii_digit()).count();
        let dots = word[digits..].iter().take_while(|&&b| b == b'.').count();
        let after_number = &word[digits + dots..];
        if let Some(known) = Self::result_or_move(after_number) {
            return known;
        }
        if matches!(after_number, b"e.p." | b"ep")
            || !after_number.iter().any(u8::is_ascii_alphanumeric)
        {
            return Self::Nothing;
        }
        Self::Unreadable
    }

    fn result_or_move(word: &[u8]) -> Option<Self> {
        for result in ["1-0", "0-1", "1/2-1/2", "*"] {
            if word == result.as_bytes() {
                return Some(Self::Result(result));
            }
        }
        if word == b"1/2" {
            return Some(Self::Result("1/2-1/2"));
        }
        let word = word
            .strip_suffix(b"e.p.")
            .or_else(|| word.strip_suffix(b"ep"))
            .unwrap_or(word);
        // Two plus signs are an old way to write double check or mate.
        let word = if word.ends_with(b"++") {
            &word[..word.len() - 1]
        } else {
            word
        };
        // Castling is often written with zeros instead of the letter O.
        let (castling, suffix) = match word {
            [castling @ .., b'+'] => (castling, Some(Suffix::Check)),
            [castling @ .., b'#'] => (castling, Some(Suffix::Checkmate)),
            _ => (word, None),
        };
        let side = match castling {
            b"0-0" => Some(CastlingSide::KingSide),
            b"0-0-0" => Some(CastlingSide::QueenSide),
            _ => None,
        };
        if let Some(side) = side {
            return Some(Self::Move(SanPlus {
                san: San::Castle(side),
                suffix,
            }));
        }
        SanPlus::from_ascii(word).ok().map(Self::Move)
    }
}

/// The word with long dashes, one-half signs and ellipses written in ASCII, whether they are UTF-8 or
/// Windows-1252: a file is cut into games before its text encoding is known.
fn plain(word: &[u8]) -> Cow<'_, [u8]> {
    const SIGNS: [(&[u8], &[u8]); 8] = [
        ("–".as_bytes(), b"-"),
        ("—".as_bytes(), b"-"),
        ("½".as_bytes(), b"1/2"),
        ("…".as_bytes(), b"..."),
        (b"\x96", b"-"),
        (b"\x97", b"-"),
        (b"\xbd", b"1/2"),
        (b"\x85", b"..."),
    ];
    if word.is_ascii() {
        return Cow::Borrowed(word);
    }
    let mut plain = Vec::with_capacity(word.len() + 4);
    let mut rest = word;
    while let [first, after @ ..] = rest {
        if let Some((sign, ascii)) = SIGNS.iter().find(|(sign, _)| rest.starts_with(sign)) {
            plain.extend_from_slice(ascii);
            rest = &rest[sign.len()..];
        } else {
            plain.push(*first);
            rest = after;
        }
    }
    Cow::Owned(plain)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tag<'a>(name: &'a str, value: &'a str) -> Token<'a> {
        Token::Tag {
            name: name.as_bytes(),
            value: value.as_bytes(),
        }
    }

    fn lex(text: &str) -> Vec<Token<'_>> {
        Lexer::new(text.as_bytes()).collect()
    }

    #[test]
    fn tags_are_read_with_their_slips() {
        assert_eq!(
            lex(
                "[Event \"A \\\"b\\\" \\\\\"]\r\n  [White \"X\"] [Black\"Y\"]\n[Site \"open]\n[ Round 3]\n[Empty]"
            ),
            [
                tag("Event", "A \\\"b\\\" \\\\"),
                tag("White", "X"),
                tag("Black", "Y"),
                tag("Site", "open"),
                tag("Round", "3"),
                tag("Empty", ""),
            ]
        );
    }

    #[test]
    fn movetext_is_split_at_every_sign() {
        assert_eq!(
            lex("[E \"x\"] 1.e4!?$1$14{ a\n[B \"no\"] }(d4)e5*;end [%\n% skipped\n}f4"),
            [
                tag("E", "x"),
                Token::Word(b"1.e4"),
                Token::Glyph(5),
                Token::Glyph(1),
                Token::Glyph(14),
                Token::Comment(b" a\n[B \"no\"] "),
                Token::VariationStart,
                Token::Word(b"d4"),
                Token::VariationEnd,
                Token::Word(b"e5"),
                Token::Word(b"*"),
                Token::Comment(b"end [%"),
                Token::StrayClose,
                Token::Word(b"f4"),
            ]
        );
        assert_eq!(
            lex("*e4! e5? d4!! d5?? f4!? f5?! c4!!! c5"),
            [
                Token::Word(b"*"),
                Token::Word(b"e4"),
                Token::Glyph(1),
                Token::Word(b"e5"),
                Token::Glyph(2),
                Token::Word(b"d4"),
                Token::Glyph(3),
                Token::Word(b"d5"),
                Token::Glyph(4),
                Token::Word(b"f4"),
                Token::Glyph(5),
                Token::Word(b"f5"),
                Token::Glyph(6),
                Token::Word(b"c4"),
                Token::Word(b"c5"),
            ]
        );
        assert_eq!(lex("e4 { open"), [Token::Word(b"e4"), Token::OpenComment]);
    }

    #[test]
    fn words_mean_moves_results_or_nothing() {
        let san = |san: &str| Word::Move(san.parse().unwrap());
        for (word, meaning) in [
            ("e4", san("e4")),
            ("12...Nf6+", san("Nf6+")),
            ("1…e5", san("e5")),
            ("0-0", san("O-O")),
            ("0-0+", san("O-O+")),
            ("0-0-0#", san("O-O-O#")),
            ("4.0–0–0#", san("O-O-O#")),
            ("1-0", Word::Result("1-0")),
            ("35.0—1", Word::Result("0-1")),
            ("½-½", Word::Result("1/2-1/2")),
            ("*", Word::Result("*")),
            ("12.", Word::Nothing),
            ("+-", Word::Nothing),
            ("e.p.", Word::Nothing),
            ("ep", Word::Nothing),
            ("exd6e.p.", san("exd6")),
            ("Nf3++", san("Nf3+")),
            ("1/2", Word::Result("1/2-1/2")),
            ("Nf9", Word::Unreadable),
            ("e4,e5", Word::Unreadable),
            ("[Event", Word::Unreadable),
        ] {
            assert_eq!(Word::read(word.as_bytes()), meaning, "{word}");
        }
        assert_eq!(Word::read(b"\xbd-\xbd"), Word::Result("1/2-1/2"));
        assert_eq!(Word::read(b"1\x960"), Word::Result("1-0"));
    }
}
