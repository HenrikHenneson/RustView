//! Maintainability: how much of a project stays within limits that keep code
//! readable and changeable. Three things are measured, all from the
//! structure RustView already has:
//!
//! - **functions**: length, branching complexity, nesting depth and number
//!   of parameters;
//! - **files**: length, without test code;
//! - **modules**: groups of modules that call each other in a cycle.
//!
//! Every measure has a *target* (fine below it) and a *limit* (twice the
//! target or the usual lint default; above it the code should be split).
//! The score weighs code by its lines, so one huge function counts as much
//! as the many small ones it could be split into.
//!
//! A measure can be *accepted* for a function where it is deliberate: by the
//! matching Clippy lint in `#[allow(..)]` / `#[expect(..)]` on the function or
//! its `impl` / `trait` block, or by an `accept` entry in `Cargo.toml` (see
//! [`Config`]). Accepted measures do not count for the score or `--gate`, but
//! are listed, and the score counting them is shown next to it.

use rv_ir::{Body, FileId, FnId, Function, Project};

use crate::CallGraph;

pub mod baseline;
mod config;
mod cycles;
mod json;
mod markdown;
mod measures;

pub use config::{AcceptRule, Config};
pub use cycles::{Cycle, CycleLink};
pub use json::maintainability_json;
pub use markdown::maintainability_report;
pub use measures::{Level, Limit, Limits, Measure, Measures, complexity, nesting};

/// The measures of one function with a body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FnMeasures {
    pub f: FnId,
    pub lines: u32,
    pub complexity: u32,
    pub nesting: u32,
    pub params: u32,
    /// Accepted by an allowed Clippy lint on the function or its block.
    pub accepted_by_lint: Measures,
    /// Accepted by an `accept` entry of the configuration.
    pub accepted_by_config: Measures,
}

impl FnMeasures {
    fn new(f: FnId, func: &Function, body: &Body, config: &Config) -> Self {
        let mut by_lint = Measures::default();
        for m in Measure::ALL {
            if func.allowed_lints.iter().any(|l| l == m.lint()) {
                by_lint.insert(m);
            }
        }
        FnMeasures {
            f,
            lines: func.body_span.as_ref().unwrap_or(&func.span).line_count(),
            complexity: complexity(body),
            nesting: nesting(body),
            params: func.sig.params.iter().filter(|p| p.pat != "self").count() as u32,
            accepted_by_lint: by_lint,
            accepted_by_config: config.accepted(&func.qual_path),
        }
    }

    /// Measures accepted either way.
    pub fn accepted(&self) -> Measures {
        self.accepted_by_lint.union(self.accepted_by_config)
    }

    /// Accepted measures that are over their target, i.e. findings that
    /// accepting removed.
    pub fn accepted_findings(&self, limits: &Limits) -> Measures {
        let mut found = Measures::default();
        for m in self.accepted().iter() {
            if limits.of(m).level(self.value(m)) != Level::Ok {
                found.insert(m);
            }
        }
        found
    }

    pub fn value(&self, measure: Measure) -> u32 {
        match measure {
            Measure::Lines => self.lines,
            Measure::Complexity => self.complexity,
            Measure::Nesting => self.nesting,
            Measure::Params => self.params,
        }
    }

    /// The worst level of its measures that are not accepted.
    pub fn level(&self, limits: &Limits) -> Level {
        let accepted = self.accepted();
        Measure::ALL
            .iter()
            .filter(|&&m| !accepted.contains(m))
            .map(|&m| limits.of(m).level(self.value(m)))
            .max()
            .unwrap_or(Level::Ok)
    }

    /// The worst level of all its measures, accepted ones included.
    pub fn level_counting_accepted(&self, limits: &Limits) -> Level {
        Measure::ALL
            .iter()
            .map(|&m| limits.of(m).level(self.value(m)))
            .max()
            .unwrap_or(Level::Ok)
    }

    /// How far the worst measure that is not accepted is over its limit
    /// (1.0 = at the limit).
    pub fn excess(&self, limits: &Limits) -> f32 {
        let accepted = self.accepted();
        Measure::ALL
            .iter()
            .filter(|&&m| !accepted.contains(m))
            .map(|&m| self.value(m) as f32 / limits.of(m).max.max(1) as f32)
            .fold(0.0, f32::max)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileMeasures {
    pub file: FileId,
    /// Without the lines of test-only items (`#[cfg(test)]`, `#[test]`).
    pub lines: u32,
}

/// Lines of code by [`Level`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shares {
    pub ok: u64,
    pub over_target: u64,
    pub over_limit: u64,
}

impl Shares {
    fn add(&mut self, level: Level, lines: u32) {
        let slot = match level {
            Level::Ok => &mut self.ok,
            Level::OverTarget => &mut self.over_target,
            Level::OverLimit => &mut self.over_limit,
        };
        *slot += u64::from(lines);
    }

    pub fn total(&self) -> u64 {
        self.ok + self.over_target + self.over_limit
    }

    /// Percent of `part` in the total (100 for an empty total).
    pub fn percent(&self, part: u64) -> u32 {
        match self.total() {
            0 => 100,
            total => (part * 100 / total) as u32,
        }
    }

    /// 0–100: code within the targets counts fully, code between target and
    /// limit half, code over a limit not at all.
    pub fn score(&self) -> u32 {
        match self.total() {
            0 => 100,
            total => ((self.ok * 2 + self.over_target) * 50 / total) as u32,
        }
    }

    /// [`Shares::score`] without rounding.
    pub fn exact_score(&self) -> f64 {
        match self.total() {
            0 => 100.0,
            total => (self.ok * 2 + self.over_target) as f64 * 50.0 / total as f64,
        }
    }
}

/// 0–100 each; `total` weighs functions 60 %, files 20 % and modules 20 %.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Score {
    pub functions: u32,
    pub files: u32,
    pub modules: u32,
    pub total: u32,
}

/// [`Score`] without rounding, for comparing runs and versions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExactScore {
    pub functions: f64,
    pub files: f64,
    pub modules: f64,
    pub total: f64,
}

impl Score {
    /// School grade from the total: A (≥ 90) to E (< 50).
    pub fn grade(&self) -> char {
        match self.total {
            90.. => 'A',
            80.. => 'B',
            65.. => 'C',
            50.. => 'D',
            _ => 'E',
        }
    }
}

/// The maintainability of a project.
#[derive(Clone, Debug)]
pub struct Maintainability {
    pub limits: Limits,
    /// The settings from `Cargo.toml` as they were understood.
    pub config: Config,
    /// Functions with a body, worst first.
    pub functions: Vec<FnMeasures>,
    /// Files with analyzed modules, longest first.
    pub files: Vec<FileMeasures>,
    /// Modules that call each other in a cycle, largest group first.
    pub cycles: Vec<Cycle>,
    /// Groups of modules that are a cycle only if method calls matched by
    /// name alone are real calls, with those links. Listed, but neither
    /// part of the score nor a violation.
    pub possible_cycles: Vec<Cycle>,
    /// Modules that contain functions.
    pub modules: usize,
}

impl Maintainability {
    /// With the limits and accepted findings of the project's configuration.
    pub fn new(project: &Project, calls: &CallGraph) -> Self {
        let config = Config::new(&project.maintainability);
        let limits = config.limits(Limits::default());
        Self::with_config(project, calls, limits, config)
    }

    /// With `limits` and without configuration (attributes still count).
    pub fn with_limits(project: &Project, calls: &CallGraph, limits: Limits) -> Self {
        Self::with_config(project, calls, limits, Config::default())
    }

    pub fn with_config(
        project: &Project,
        calls: &CallGraph,
        limits: Limits,
        config: Config,
    ) -> Self {
        let mut functions: Vec<FnMeasures> = project
            .functions
            .iter()
            .enumerate()
            .filter_map(|(i, func)| {
                let body = func.body.as_ref()?;
                Some(FnMeasures::new(FnId(i as u32), func, body, &config))
            })
            .collect();
        functions.sort_by(|a, b| {
            b.excess(&limits)
                .total_cmp(&a.excess(&limits))
                .then(a.f.cmp(&b.f))
        });
        let found = cycles::find(project, calls);
        Maintainability {
            limits,
            config,
            functions,
            files: files(project),
            cycles: found.cycles,
            possible_cycles: found.possible,
            modules: project
                .modules
                .iter()
                .filter(|m| !m.functions.is_empty())
                .count(),
        }
    }

    pub fn fn_level(&self, f: &FnMeasures) -> Level {
        f.level(&self.limits)
    }

    pub fn file_level(&self, f: &FileMeasures) -> Level {
        self.limits.file_lines.level(f.lines)
    }

    /// Function lines by level.
    pub fn fn_shares(&self) -> Shares {
        let mut shares = Shares::default();
        for f in &self.functions {
            shares.add(self.fn_level(f), f.lines);
        }
        shares
    }

    /// Function lines by level, accepted measures counted as well.
    pub fn fn_shares_counting_accepted(&self) -> Shares {
        let mut shares = Shares::default();
        for f in &self.functions {
            shares.add(f.level_counting_accepted(&self.limits), f.lines);
        }
        shares
    }

    /// Functions with accepted measures over their target, worst first.
    pub fn accepted(&self) -> Vec<&FnMeasures> {
        let mut found: Vec<&FnMeasures> = self
            .functions
            .iter()
            .filter(|f| !f.accepted_findings(&self.limits).is_empty())
            .collect();
        found.sort_by_key(|f| std::cmp::Reverse(f.level_counting_accepted(&self.limits)));
        found
    }

    /// File lines by level.
    pub fn file_shares(&self) -> Shares {
        let mut shares = Shares::default();
        for f in &self.files {
            shares.add(self.file_level(f), f.lines);
        }
        shares
    }

    /// Modules that are part of a cycle.
    pub fn modules_in_cycles(&self) -> usize {
        self.cycles.iter().map(|c| c.modules.len()).sum()
    }

    pub fn score(&self) -> Score {
        Self::rounded(
            self.fn_shares().score(),
            self.file_shares().score(),
            self.module_score(),
        )
    }

    /// The score with accepted measures counted as if they were not accepted.
    pub fn score_counting_accepted(&self) -> Score {
        Self::rounded(
            self.fn_shares_counting_accepted().score(),
            self.file_shares().score(),
            self.module_score(),
        )
    }

    /// The score without rounding; `counting_accepted` as in
    /// [`Maintainability::score_counting_accepted`].
    pub fn exact_score(&self, counting_accepted: bool) -> ExactScore {
        let fns = match counting_accepted {
            true => self.fn_shares_counting_accepted(),
            false => self.fn_shares(),
        };
        let functions = fns.exact_score();
        let files = self.file_shares().exact_score();
        let modules = match self.modules {
            0 => 100.0,
            n => 100.0 * n.saturating_sub(self.modules_in_cycles()) as f64 / n as f64,
        };
        ExactScore {
            functions,
            files,
            modules,
            total: (functions * 60.0 + files * 20.0 + modules * 20.0) / 100.0,
        }
    }

    fn module_score(&self) -> u32 {
        match self.modules {
            0 => 100,
            n => (100 * n.saturating_sub(self.modules_in_cycles()) / n) as u32,
        }
    }

    fn rounded(functions: u32, files: u32, modules: u32) -> Score {
        Score {
            functions,
            files,
            modules,
            total: (functions * 60 + files * 20 + modules * 20) / 100,
        }
    }

    /// Functions and files over a limit plus module cycles: what a strict
    /// check (`--gate`) does not accept.
    pub fn violations(&self) -> usize {
        let fns = self
            .functions
            .iter()
            .filter(|f| self.fn_level(f) == Level::OverLimit);
        let files = self
            .files
            .iter()
            .filter(|f| self.file_level(f) == Level::OverLimit);
        fns.count() + files.count() + self.cycles.len()
    }
}

/// Files that hold analyzed modules, longest first. Test code does not
/// count, wherever it is: neither an inline `#[cfg(test)] mod tests { .. }`
/// nor the file of `#[cfg(test)] mod tests;`.
pub(crate) fn files(project: &Project) -> Vec<FileMeasures> {
    let mut ids: Vec<FileId> = project.modules.iter().map(|m| m.file).collect();
    ids.sort();
    ids.dedup();
    let mut files: Vec<FileMeasures> = ids
        .into_iter()
        .map(|file| FileMeasures {
            file,
            lines: project.file(file).code_lines(),
        })
        .collect();
    files.sort_by_key(|f| (std::cmp::Reverse(f.lines), f.file));
    files
}
