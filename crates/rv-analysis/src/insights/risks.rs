//! Places where a function can end the program or leaves the checks of the
//! compiler: `unwrap`, `expect`, `panic!` and friends, open `todo!`s and
//! `unsafe` blocks, with or without the `// SAFETY:` comment that says why
//! they are sound.

use rv_ir::{FnId, Project};

use super::tokens::{FnTokens, Kind, Token};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RiskKind {
    /// `.unwrap()`; not on `lock()`, `read()` and `write()`, where passing
    /// on the panic of another thread is the usual intention.
    Unwrap,
    /// `.expect("…")`
    Expect,
    /// `panic!`, `unreachable!`
    Panic,
    /// `todo!`, `unimplemented!`
    Todo,
    /// An `unsafe` block below a `// SAFETY:` comment.
    Unsafe,
    /// An `unsafe` block without one.
    UnexplainedUnsafe,
}

impl RiskKind {
    pub const ALL: [RiskKind; 6] = [
        RiskKind::Unwrap,
        RiskKind::Expect,
        RiskKind::Panic,
        RiskKind::Todo,
        RiskKind::Unsafe,
        RiskKind::UnexplainedUnsafe,
    ];

    pub fn label(self) -> &'static str {
        match self {
            RiskKind::Unwrap => "unwrap",
            RiskKind::Expect => "expect",
            RiskKind::Panic => "panic",
            RiskKind::Todo => "todo",
            RiskKind::Unsafe => "unsafe with SAFETY comment",
            RiskKind::UnexplainedUnsafe => "unsafe without SAFETY comment",
        }
    }

    /// Ends the thread when reached (or when the value is missing).
    pub fn panics(self) -> bool {
        !matches!(self, RiskKind::Unsafe | RiskKind::UnexplainedUnsafe)
    }
}

/// The risky places of a function, in source order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FnRisks {
    pub f: FnId,
    /// (line, kind)
    pub sites: Vec<(u32, RiskKind)>,
}

impl FnRisks {
    pub fn count(&self, kind: RiskKind) -> usize {
        self.sites.iter().filter(|(_, k)| *k == kind).count()
    }

    /// Sites that can panic.
    pub fn panics(&self) -> usize {
        self.sites.iter().filter(|(_, k)| k.panics()).count()
    }
}

/// Functions with at least one risky place, the most panics first.
pub(super) fn find(project: &Project, functions: &[FnTokens]) -> Vec<FnRisks> {
    let mut found: Vec<FnRisks> = functions
        .iter()
        .map(|f| FnRisks {
            f: f.f,
            sites: sites(project, f),
        })
        .filter(|r| !r.sites.is_empty())
        .collect();
    found.sort_by_key(|r| (std::cmp::Reverse(r.panics()), r.f));
    found
}

fn sites(project: &Project, f: &FnTokens) -> Vec<(u32, RiskKind)> {
    let file = project.file(project.function(f.f).name_span.file);
    let explained = |line| is_explained(&file.text, line);
    (0..f.tokens.len())
        .filter_map(|i| Some((f.tokens[i].line, site(&f.tokens, i, &explained)?)))
        .collect()
}

/// The risk of the token at `i`, judged by its neighbours.
fn site(tokens: &[Token], i: usize, explained: &dyn Fn(u32) -> bool) -> Option<RiskKind> {
    if tokens[i].kind != Kind::Word {
        return None;
    }
    let is = |k: usize, text: &str| tokens.get(k).is_some_and(|t| t.text == text);
    let method = i > 0 && is(i - 1, ".") && is(i + 1, "(");
    let macro_call = is(i + 1, "!") && !is(i + 2, "=");
    match tokens[i].text {
        "unwrap" if method && is(i + 2, ")") && !after_lock(tokens, i) => Some(RiskKind::Unwrap),
        // With a text it is `Option`/`Result`; parsers have an `expect` too.
        "expect" if method && tokens.get(i + 2).is_some_and(|t| t.kind == Kind::Str) => {
            Some(RiskKind::Expect)
        }
        "panic" | "unreachable" if macro_call => Some(RiskKind::Panic),
        "todo" | "unimplemented" if macro_call => Some(RiskKind::Todo),
        "unsafe" if is(i + 1, "{") => Some(if explained(tokens[i].line) {
            RiskKind::Unsafe
        } else {
            RiskKind::UnexplainedUnsafe
        }),
        _ => None,
    }
}

/// `.lock().unwrap()`: `i` is the `unwrap`.
fn after_lock(tokens: &[Token], i: usize) -> bool {
    i >= 4
        && matches!(tokens[i - 4].text, "lock" | "read" | "write")
        && tokens[i - 3].text == "("
        && tokens[i - 2].text == ")"
}

/// Whether the `unsafe` block on `line` has a comment with "safety" on its
/// line, at the start of the block, or above the statement it is part of.
fn is_explained(text: &str, line: u32) -> bool {
    let lines: Vec<&str> = text.lines().collect();
    let at = line as usize - 1;
    let says = |l: &str| {
        l.split_once("//")
            .is_some_and(|(_, c)| c.to_lowercase().contains("safety"))
    };
    let here = lines[at..].iter().take(2).any(|l| says(l));
    here || lines[..at]
        .iter()
        .rev()
        .map(|l| l.trim())
        // Up to the end of the statement before; comments end with anything.
        .take_while(|l| l.starts_with("//") || !(l.is_empty() || l.ends_with([';', '{', '}', ','])))
        .any(says)
}
