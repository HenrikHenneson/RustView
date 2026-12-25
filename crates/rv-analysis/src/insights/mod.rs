//! Insights: what the structure and the history of a project say about where
//! work on it is expensive or risky, beside the maintainability score.
//!
//! - **hot spots**: files that are complex *and* change often;
//! - **change coupling**: files that change together though the code does not
//!   show a connection;
//! - **duplicates**: the same code in several places;
//! - **panics and `unsafe`**: where a function can end the program;
//! - **hubs**: modules many others depend on and that depend on many;
//! - **tests** per package.
//!
//! None of it counts for the score or `--gate`: these are places to look
//! at, not limits to stay under.

use std::collections::{HashMap, HashSet};

use rv_ir::{FileId, FnId, History, Project};

use crate::CallGraph;
use crate::maintainability;

mod changes;
mod clones;
mod coupling;
mod json;
mod markdown;
mod risks;
mod tokens;

pub use changes::{Churn, CoChange, MAX_COMMIT_FILES, MIN_DEGREE, MIN_TOGETHER};
pub use clones::{Duplicate, MIN_LINES, MIN_TOKENS, Place};
pub use coupling::{HUB, ModuleCoupling};
pub use json::insights_json;
pub use markdown::insights_report;
pub use risks::{FnRisks, RiskKind};

/// One file with everything that is counted per file. Test code is left out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileInsight {
    pub file: FileId,
    pub lines: u32,
    /// Sum of the [`maintainability::complexity`] of its functions.
    pub complexity: u32,
    /// Lines that also exist elsewhere.
    pub duplicated: u32,
    /// Places that can panic.
    pub panics: u32,
    pub unsafe_blocks: u32,
    pub churn: Churn,
}

impl FileInsight {
    /// Complexity times commits: high for code that is hard to change and
    /// has to be changed often.
    pub fn heat(&self) -> u64 {
        u64::from(self.complexity) * u64::from(self.churn.commits)
    }
}

/// Size and tests of a package.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PackageInsight {
    /// Index into [`Project::packages`].
    pub package: usize,
    pub lines: u32,
    pub panics: u32,
    pub test_fns: u32,
}

/// The part of the history the insights are based on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Period {
    pub days: u32,
    pub commits: usize,
    pub authors: usize,
    pub shallow: bool,
}

#[derive(Clone, Debug)]
pub struct Insights {
    /// The hottest first, without history the most complex.
    pub files: Vec<FileInsight>,
    pub packages: Vec<PackageInsight>,
    /// `None` if there is no history to read.
    pub period: Option<Period>,
    /// Pairs without a visible connection first.
    pub co_changes: Vec<CoChange>,
    /// The most removable lines first.
    pub duplicates: Vec<Duplicate>,
    /// Functions with risky places, the most panics first.
    pub risks: Vec<FnRisks>,
    /// Modules with calls to or from others, the most connected first.
    pub modules: Vec<ModuleCoupling>,
}

impl Insights {
    pub fn new(project: &Project, calls: &CallGraph, history: Option<&History>) -> Self {
        let functions = tokens::functions(project);
        let clones = clones::find(project, &functions);
        let risks = risks::find(project, &functions);
        let churn = history.map(changes::churn).unwrap_or_default();
        let complexity = complexity(project, functions.iter().map(|f| f.f));

        let mut files: Vec<FileInsight> = maintainability::files(project)
            .iter()
            .map(|m| FileInsight {
                file: m.file,
                lines: m.lines,
                complexity: complexity.get(&m.file).copied().unwrap_or(0),
                duplicated: clones.lines.get(&m.file).map_or(0, |l| l.len() as u32),
                panics: 0,
                unsafe_blocks: 0,
                churn: churn.get(&m.file).copied().unwrap_or_default(),
            })
            .collect();
        count_risks(project, &risks, &mut files);
        files.sort_by_key(|f| (std::cmp::Reverse((f.heat(), f.complexity)), f.file));

        let shown: HashSet<FileId> = files.iter().map(|f| f.file).collect();
        Insights {
            packages: packages(project, &files),
            files,
            period: history.map(period),
            co_changes: history.map_or(Vec::new(), |h| {
                changes::co_changes(project, calls, h, &shown)
            }),
            duplicates: clones.duplicates,
            risks,
            modules: coupling::find(project, calls),
        }
    }

    /// Lines of all files, without tests.
    pub fn lines(&self) -> u32 {
        self.files.iter().map(|f| f.lines).sum()
    }

    /// Lines that are part of a duplicate.
    pub fn duplicated(&self) -> u32 {
        self.files.iter().map(|f| f.duplicated).sum()
    }

    /// Share of the lines that are part of a duplicate, in percent.
    pub fn duplicated_percent(&self) -> f32 {
        100.0 * self.duplicated() as f32 / self.lines().max(1) as f32
    }

    /// Number of places of a kind in the whole project.
    pub fn count(&self, kind: RiskKind) -> usize {
        self.risks.iter().map(|r| r.count(kind)).sum()
    }

    /// Modules that many others call and that call many.
    pub fn hubs(&self) -> impl Iterator<Item = &ModuleCoupling> {
        self.modules.iter().filter(|m| m.is_hub())
    }

    /// Files that changed in the period and have branches, the hottest first.
    pub fn hot_spots(&self) -> impl Iterator<Item = &FileInsight> {
        self.files.iter().filter(|f| f.heat() > 0)
    }

    pub fn risks_of(&self, f: FnId) -> Option<&FnRisks> {
        self.risks.iter().find(|r| r.f == f)
    }

    /// Duplicates with a part in `f`.
    pub fn duplicates_of(&self, f: FnId) -> impl Iterator<Item = &Duplicate> {
        self.duplicates
            .iter()
            .filter(move |d| d.places.iter().any(|p| p.f == f))
    }
}

fn period(history: &History) -> Period {
    let authors: HashSet<&str> = history.commits.iter().map(|c| c.author.as_str()).collect();
    Period {
        days: history.days,
        commits: history.commits.len(),
        authors: authors.len(),
        shallow: history.shallow,
    }
}

/// Complexity per file. A function nested in another one is measured on its
/// own, so those of `outer` functions alone would miss it.
fn complexity(project: &Project, outer: impl Iterator<Item = FnId>) -> HashMap<FileId, u32> {
    let mut starts: HashSet<(FileId, u32)> = outer
        .map(|f| &project.function(f).name_span)
        .map(|s| (s.file, s.bytes.start))
        .collect();
    let mut found: HashMap<FileId, u32> = HashMap::new();
    for func in &project.functions {
        let Some(body) = &func.body else { continue };
        let nested = matches!(func.owner, rv_ir::FnOwner::Nested { .. });
        let start = (func.name_span.file, func.name_span.bytes.start);
        // Each once, also if the file belongs to two targets.
        let first = if nested {
            starts.insert(start)
        } else {
            starts.remove(&start)
        };
        if first {
            *found.entry(start.0).or_default() += maintainability::complexity(body);
        }
    }
    found
}

fn count_risks(project: &Project, risks: &[FnRisks], files: &mut [FileInsight]) {
    let index: HashMap<FileId, usize> =
        files.iter().enumerate().map(|(i, f)| (f.file, i)).collect();
    for r in risks {
        if let Some(&i) = index.get(&project.function(r.f).name_span.file) {
            let panics = r.panics();
            files[i].panics += panics as u32;
            files[i].unsafe_blocks += (r.sites.len() - panics) as u32;
        }
    }
}

/// Index of the package a file belongs to: the innermost folder around it.
pub fn package_of(project: &Project, file: FileId) -> Option<usize> {
    let path = &project.file(file).path;
    let mut around: Vec<(usize, usize)> = project
        .packages
        .iter()
        .enumerate()
        .filter(|(_, p)| path.starts_with(&p.root_dir))
        .map(|(i, p)| (p.root_dir.components().count(), i))
        .collect();
    around.sort_unstable();
    around.last().map(|&(_, i)| i)
}

fn packages(project: &Project, files: &[FileInsight]) -> Vec<PackageInsight> {
    let mut found: Vec<PackageInsight> = project
        .packages
        .iter()
        .enumerate()
        .map(|(package, p)| PackageInsight {
            package,
            lines: 0,
            panics: 0,
            test_fns: p.tests.test_fns,
        })
        .collect();
    for f in files {
        if let Some(p) = package_of(project, f.file) {
            found[p].lines += f.lines;
            found[p].panics += f.panics;
        }
    }
    found.retain(|p| p.lines > 0);
    found
}
