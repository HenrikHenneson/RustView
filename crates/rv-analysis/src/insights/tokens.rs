//! Function bodies as tokens: enough of Rust's lexical structure to compare
//! code independent of layout and comments, and to recognize short fixed
//! sequences such as `.unwrap()`.

use std::hash::{DefaultHasher, Hash, Hasher};

use rv_ir::{FnId, FnOwner, Project};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    /// Identifier or keyword.
    Word,
    /// Number or character.
    Literal,
    Str,
    Lifetime,
    /// A single character of punctuation.
    Punct,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Token<'t> {
    pub(super) kind: Kind,
    pub(super) text: &'t str,
    /// 1-based line in the file.
    pub(super) line: u32,
}

impl Token<'_> {
    /// Equal for tokens that count as the same in a comparison: literals of
    /// a kind are all the same, names have to match.
    pub(super) fn code(&self) -> u64 {
        let mut h = DefaultHasher::new();
        (self.kind as u8).hash(&mut h);
        if !matches!(self.kind, Kind::Literal | Kind::Str) {
            self.text.hash(&mut h);
        }
        h.finish()
    }
}

/// The body of a function as tokens.
pub(super) struct FnTokens<'p> {
    pub(super) f: FnId,
    pub(super) tokens: Vec<Token<'p>>,
}

/// The bodies of all functions. Functions nested in another one are part of
/// that one, and a file used by two targets is read once.
pub(super) fn functions(project: &Project) -> Vec<FnTokens<'_>> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for (i, func) in project.functions.iter().enumerate() {
        let Some(span) = &func.body_span else {
            continue;
        };
        let nested = matches!(func.owner, FnOwner::Nested { .. });
        if nested || !seen.insert((span.file, span.bytes.start)) {
            continue;
        }
        out.push(FnTokens {
            f: FnId(i as u32),
            tokens: tokenize(project.snippet(span), span.start.line),
        });
    }
    out
}

/// The tokens of `text`, whose first line has the number `line`.
pub(super) fn tokenize(text: &str, line: u32) -> Vec<Token<'_>> {
    let mut lexer = Lexer { text, at: 0, line };
    let mut tokens = Vec::new();
    loop {
        lexer.skip_blank();
        let (start, line) = (lexer.at, lexer.line);
        let Some(c) = lexer.peek(0) else {
            return tokens;
        };
        let kind = lexer.token(c, tokens.last().is_some_and(|t: &Token| t.text == "."));
        tokens.push(Token {
            kind,
            text: &text[start..lexer.at],
            line,
        });
    }
}

struct Lexer<'t> {
    text: &'t str,
    at: usize,
    line: u32,
}

impl Lexer<'_> {
    fn rest(&self) -> &str {
        &self.text[self.at..]
    }

    fn peek(&self, n: usize) -> Option<char> {
        self.rest().chars().nth(n)
    }

    fn bump(&mut self) {
        if let Some(c) = self.peek(0) {
            self.at += c.len_utf8();
            self.line += u32::from(c == '\n');
        }
    }

    fn bump_while(&mut self, keep: impl Fn(char) -> bool) {
        while self.peek(0).is_some_and(&keep) {
            self.bump();
        }
    }

    /// Whitespace and comments (block comments nest).
    fn skip_blank(&mut self) {
        loop {
            self.bump_while(char::is_whitespace);
            if self.rest().starts_with("//") {
                self.bump_while(|c| c != '\n');
            } else if self.rest().starts_with("/*") {
                self.block_comment();
            } else {
                return;
            }
        }
    }

    fn block_comment(&mut self) {
        let mut depth = 0;
        while !self.rest().is_empty() {
            let step = match self.rest() {
                r if r.starts_with("/*") => 1,
                r if r.starts_with("*/") => -1,
                _ => 0,
            };
            self.bump();
            if step != 0 {
                self.bump();
                depth += step;
                if depth == 0 {
                    return;
                }
            }
        }
    }

    /// Moves past the token that starts with `c`; `after_dot` keeps the
    /// fields of `x.0.1` apart.
    fn token(&mut self, c: char, after_dot: bool) -> Kind {
        if let Some((prefix, hashes)) = self.string_start() {
            self.string(prefix, hashes);
            return Kind::Str;
        }
        match c {
            _ if c.is_alphabetic() || c == '_' => self.word(),
            _ if c.is_ascii_digit() => {
                self.number(after_dot);
                Kind::Literal
            }
            '\'' => self.quote(),
            _ => {
                self.bump();
                Kind::Punct
            }
        }
    }

    fn word(&mut self) -> Kind {
        if self.rest().starts_with("b'") {
            self.bump();
            return self.quote();
        }
        if self.rest().starts_with("r#") {
            self.bump();
            self.bump();
        }
        self.bump_while(|c| c.is_alphanumeric() || c == '_');
        Kind::Word
    }

    fn number(&mut self, after_dot: bool) {
        let radix = ["0x", "0b", "0o"]
            .iter()
            .any(|p| self.rest().starts_with(p));
        let digits = |c: char| c.is_ascii_alphanumeric() || c == '_';
        let start = self.at;
        self.bump_while(digits);
        if after_dot || radix {
            return;
        }
        if self.peek(0) == Some('.') && self.peek(1).is_some_and(|c| c.is_ascii_digit()) {
            self.bump();
            self.bump_while(digits);
        }
        let exponent = self.text[start..self.at].ends_with(['e', 'E']);
        if exponent && matches!(self.peek(0), Some('+' | '-')) {
            self.bump();
            self.bump_while(digits);
        }
    }

    /// A character literal or a lifetime.
    fn quote(&mut self) -> Kind {
        let escaped = self.peek(1) == Some('\\');
        if !escaped && self.peek(2) != Some('\'') {
            self.bump();
            self.bump_while(|c| c.is_alphanumeric() || c == '_');
            return Kind::Lifetime;
        }
        self.bump();
        if escaped {
            self.bump();
        }
        self.bump();
        self.bump_while(|c| c != '\'');
        self.bump();
        Kind::Literal
    }

    /// If a string starts here: characters up to the opening quote, and the
    /// number of `#` for a raw one.
    fn string_start(&self) -> Option<(usize, Option<usize>)> {
        let quote = self.rest().find(|c| !matches!(c, 'b' | 'c' | 'r' | '#'))?;
        let before = &self.rest()[..quote];
        if !self.rest()[quote..].starts_with('"') {
            return None;
        }
        let letters = before.trim_end_matches('#');
        let hashes = before.len() - letters.len();
        match letters {
            "" | "b" | "c" if hashes == 0 => Some((quote, None)),
            "r" | "br" | "cr" => Some((quote, Some(hashes))),
            _ => None,
        }
    }

    fn string(&mut self, prefix: usize, raw: Option<usize>) {
        for _ in 0..=prefix {
            self.bump();
        }
        let end = format!("\"{}", "#".repeat(raw.unwrap_or(0)));
        while !self.rest().is_empty() {
            if self.rest().starts_with(&end) {
                end.chars().for_each(|_| self.bump());
                return;
            }
            if raw.is_none() && self.peek(0) == Some('\\') {
                self.bump();
            }
            self.bump();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(src: &str) -> Vec<&str> {
        tokenize(src, 1).iter().map(|t| t.text).collect()
    }

    #[test]
    fn literals_comments_and_lifetimes() {
        assert_eq!(
            texts("a /* x /* y */ z */ + 1.5e-3 // end\n .b"),
            ["a", "+", "1.5e-3", ".", "b"]
        );
        assert_eq!(
            texts("x.0.1 0..n 1.max(2)"),
            [
                "x", ".", "0", ".", "1", "0", ".", ".", "n", "1", ".", "max", "(", "2", ")"
            ]
        );
        assert_eq!(
            texts(r##"r#"a "q" b"# "\"" b"x" '\'' 'x' b'\n' 'a r#type 0xEE-1"##),
            [
                r##"r#"a "q" b"#"##,
                r#""\"""#,
                r#"b"x""#,
                r"'\''",
                "'x'",
                r"b'\n'",
                "'a",
                "r#type",
                "0xEE",
                "-",
                "1"
            ]
        );
    }

    #[test]
    fn lines_are_counted_through_strings_and_comments() {
        let lines: Vec<u32> = tokenize("a\n\"x\ny\" /*\n*/ b", 10)
            .iter()
            .map(|t| t.line)
            .collect();
        assert_eq!(lines, [10, 11, 13]);
    }
}
