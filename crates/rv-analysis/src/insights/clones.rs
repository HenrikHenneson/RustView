//! Duplicated code: runs of tokens that appear more than once in the bodies
//! of functions. Layout, comments and the values of literals do not matter,
//! names do — a copy in which every variable was renamed is not found.

use std::collections::{BTreeMap, HashMap, HashSet};

use rv_ir::{FileId, FnId, Project};

use super::tokens::FnTokens;

/// Shorter runs of tokens are everyday Rust, not a copy.
pub const MIN_TOKENS: usize = 70;
/// A copy covers at least this many lines.
pub const MIN_LINES: u32 = 6;
/// Different tokens a run needs: a table with one call per row repeats
/// itself, but there is nothing in it to extract.
const MIN_DISTINCT: usize = 18;
/// Earlier places compared for one position.
const MAX_CANDIDATES: usize = 24;

/// Code that exists several times.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Duplicate {
    pub tokens: u32,
    /// In project order, at least two.
    pub places: Vec<Place>,
}

/// Lines of a function.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Place {
    pub f: FnId,
    pub first: u32,
    pub last: u32,
}

impl Place {
    pub fn lines(&self) -> u32 {
        self.last - self.first + 1
    }
}

impl Duplicate {
    /// Lines that would go away if the code existed once.
    pub fn removable(&self) -> u32 {
        self.places.iter().skip(1).map(Place::lines).sum()
    }
}

pub(super) struct Found {
    /// The most removable lines first.
    pub(super) duplicates: Vec<Duplicate>,
    /// Lines that are part of a duplicate, per file.
    pub(super) lines: HashMap<FileId, HashSet<u32>>,
}

pub(super) fn find(project: &Project, functions: &[FnTokens]) -> Found {
    let stream = Stream::new(functions);
    // Keyed by the start of the first occurrence.
    let mut groups: BTreeMap<usize, (usize, Vec<Place>)> = BTreeMap::new();
    let mut seen: HashMap<u64, Vec<usize>> = HashMap::new();
    let windows = stream.window_hashes();
    let mut free = 0;
    for (at, hash) in windows.iter().enumerate() {
        if at >= free
            && let Some((from, len)) = stream.longest(at, seen.get(hash))
            && let Some(copy) = stream.place(at, len)
            && let Some(source) = stream.place(from, len)
        {
            let group = groups.entry(from).or_insert((len, vec![source]));
            group.0 = group.0.min(len);
            group.1.push(copy);
            free = at + len;
        }
        seen.entry(*hash).or_default().push(at);
    }

    let mut lines: HashMap<FileId, HashSet<u32>> = HashMap::new();
    let mut duplicates: Vec<Duplicate> = Vec::new();
    for (tokens, places) in groups.into_values() {
        for p in &places {
            let file = project.function(p.f).name_span.file;
            lines.entry(file).or_default().extend(p.first..=p.last);
        }
        duplicates.push(Duplicate {
            tokens: tokens as u32,
            places,
        });
    }
    duplicates.sort_by_key(|d| (std::cmp::Reverse(d.removable()), d.places[0]));
    Found { duplicates, lines }
}

/// The tokens of all functions in one row.
struct Stream {
    codes: Vec<u64>,
    lines: Vec<u32>,
    /// The function of each token; a run never leaves its function.
    owner: Vec<FnId>,
}

impl Stream {
    fn new(functions: &[FnTokens]) -> Self {
        let mut s = Stream {
            codes: Vec::new(),
            lines: Vec::new(),
            owner: Vec::new(),
        };
        for f in functions {
            for t in &f.tokens {
                s.codes.push(t.code());
                s.lines.push(t.line);
                s.owner.push(f.f);
            }
        }
        s
    }

    /// A hash of the [`MIN_TOKENS`] tokens from each position on.
    fn window_hashes(&self) -> Vec<u64> {
        const BASE: u64 = 0x100_0000_01b3;
        if self.codes.len() < MIN_TOKENS {
            return Vec::new();
        }
        let top = (1..MIN_TOKENS).fold(1u64, |p, _| p.wrapping_mul(BASE));
        let push = |h: u64, c: u64| h.wrapping_mul(BASE).wrapping_add(c);
        let mut hash = self.codes[..MIN_TOKENS].iter().fold(0, |h, &c| push(h, c));
        let mut out = vec![hash];
        for (old, new) in self.codes.iter().zip(&self.codes[MIN_TOKENS..]) {
            hash = push(hash.wrapping_sub(old.wrapping_mul(top)), *new);
            out.push(hash);
        }
        out
    }

    /// The longest run from `at` on that is also at one of the earlier
    /// `candidates`, as (start there, length).
    fn longest(&self, at: usize, candidates: Option<&Vec<usize>>) -> Option<(usize, usize)> {
        candidates?
            .iter()
            .take(MAX_CANDIDATES)
            .map(|&from| (from, self.common(from, at)))
            .filter(|&(_, len)| len >= MIN_TOKENS)
            .max_by_key(|&(from, len)| (len, std::cmp::Reverse(from)))
            .filter(|&(from, len)| self.is_varied(from, len))
    }

    /// Number of equal tokens from `a` and from the later `b` on, without
    /// overlap and within their functions.
    fn common(&self, a: usize, b: usize) -> usize {
        (0..b - a)
            .take_while(|&i| {
                b + i < self.codes.len()
                    && self.codes[a + i] == self.codes[b + i]
                    && self.owner[a + i] == self.owner[a]
                    && self.owner[b + i] == self.owner[b]
            })
            .count()
    }

    fn is_varied(&self, from: usize, len: usize) -> bool {
        let distinct: HashSet<u64> = self.codes[from..from + len].iter().copied().collect();
        distinct.len() >= MIN_DISTINCT
    }

    /// `None` if the run covers too few lines.
    fn place(&self, from: usize, len: usize) -> Option<Place> {
        let place = Place {
            f: self.owner[from],
            first: self.lines[from],
            last: self.lines[from + len - 1],
        };
        (place.lines() >= MIN_LINES).then_some(place)
    }
}
