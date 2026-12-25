//! What the history says: how often each file changes, and which files
//! change together.

use std::collections::{BTreeMap, HashMap, HashSet};

use rv_ir::{FileId, History, Project};

use super::tokens::{Kind, tokenize};
use crate::CallGraph;

/// Commits with more files than this are renames, reformatting or imports;
/// they say nothing about which files belong together.
pub const MAX_COMMIT_FILES: usize = 25;
/// Files that changed together less often are left out.
pub const MIN_TOGETHER: u32 = 5;
/// Share of the changes two files have to have in common.
pub const MIN_DEGREE: f32 = 0.5;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Churn {
    /// Commits that changed the file.
    pub commits: u32,
    /// Lines added and deleted.
    pub lines: u32,
    pub authors: u32,
}

/// Two files that often change in the same commit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoChange {
    pub a: FileId,
    pub b: FileId,
    /// Commits that changed both.
    pub together: u32,
    /// `together` as a share of the average number of commits of the two.
    pub degree: f32,
    /// A function in one of them calls one in the other, or one names the
    /// module of the other (`use`, `mod`, a path). If not, the code does not
    /// show why they belong together.
    pub linked: bool,
}

pub(super) fn churn(history: &History) -> HashMap<FileId, Churn> {
    let mut found: HashMap<FileId, Churn> = HashMap::new();
    let mut authors: HashSet<(FileId, &str)> = HashSet::new();
    for commit in &history.commits {
        for change in &commit.files {
            let c = found.entry(change.file).or_default();
            c.commits += 1;
            c.lines += change.added + change.deleted;
            c.authors += u32::from(authors.insert((change.file, &commit.author)));
        }
    }
    found
}

/// Pairs of the `shown` files that change together, the closest first.
pub(super) fn co_changes(
    project: &Project,
    calls: &CallGraph,
    history: &History,
    shown: &HashSet<FileId>,
) -> Vec<CoChange> {
    let mut commits: HashMap<FileId, u32> = HashMap::new();
    let mut pairs: BTreeMap<(FileId, FileId), u32> = BTreeMap::new();
    for commit in &history.commits {
        if commit.files.len() > MAX_COMMIT_FILES {
            continue;
        }
        let mut files: Vec<FileId> = commit.files.iter().map(|c| c.file).collect();
        files.retain(|f| shown.contains(f));
        files.sort_unstable();
        files.dedup();
        for (i, &a) in files.iter().enumerate() {
            *commits.entry(a).or_default() += 1;
            for &b in &files[i + 1..] {
                *pairs.entry((a, b)).or_default() += 1;
            }
        }
    }
    let linked = linked_files(project, calls);
    let mut found: Vec<CoChange> = pairs
        .into_iter()
        .map(|((a, b), together)| CoChange {
            a,
            b,
            together,
            degree: 2.0 * together as f32 / (commits[&a] + commits[&b]) as f32,
            linked: linked.contains(&(a, b)),
        })
        .filter(|c| c.together >= MIN_TOGETHER && c.degree >= MIN_DEGREE)
        .collect();
    let mut words = HashMap::new();
    for c in found.iter_mut().filter(|c| !c.linked) {
        c.linked = names_module(project, &mut words, c.a, c.b)
            || names_module(project, &mut words, c.b, c.a);
    }
    found.sort_by(|x, y| {
        x.linked
            .cmp(&y.linked)
            .then(y.degree.total_cmp(&x.degree))
            .then(y.together.cmp(&x.together))
            .then((x.a, x.b).cmp(&(y.a, y.b)))
    });
    found
}

/// Pairs of files (smaller id first) with a call between them; a guessed
/// call counts, to not claim a hidden dependency where there may be none.
fn linked_files(project: &Project, calls: &CallGraph) -> HashSet<(FileId, FileId)> {
    calls
        .edges
        .iter()
        .map(|e| {
            let a = project.function(e.caller).name_span.file;
            let b = project.function(e.callee).name_span.file;
            (a.min(b), a.max(b))
        })
        .collect()
}

/// Whether the code of `from` contains the name of the module in file `to`.
/// `words` keeps the names used in the files read so far.
fn names_module<'p>(
    project: &'p Project,
    words: &mut HashMap<FileId, HashSet<&'p str>>,
    from: FileId,
    to: FileId,
) -> bool {
    let used = words.entry(from).or_insert_with(|| {
        tokenize(&project.file(from).text, 1)
            .iter()
            .filter(|t| t.kind == Kind::Word)
            .map(|t| t.text)
            .collect()
    });
    project
        .modules
        .iter()
        .filter(|m| m.file == to && !m.inline)
        .any(|m| used.contains(m.name.as_str()))
}
