//! The maintainability settings of a project, read from `Cargo.toml`:
//!
//! ```toml
//! [package.metadata.rustview.maintainability]   # or [workspace.metadata.…]
//! accept = ["diffusion::vorlaeufig: parameters", "konvektion::*: parameters, lines"]
//! limits = { parameters = { target = 6, limit = 8 }, file_lines = { target = 400, limit = 800 } }
//! ```
//!
//! An `accept` entry is a function path and the measures accepted for it. The
//! path matches the end of a function's path (`vorlaeufig`,
//! `diffusion::vorlaeufig` and `cfd::diffusion::vorlaeufig` all name
//! `cfd::diffusion::vorlaeufig`); `*` stands for one path segment.

use std::path::PathBuf;

use rv_ir::MaintainabilityConfig;

use super::measures::{Limit, Limits, Measure, Measures};

/// What `limits` keys are called; the function measures use [`Measure::label`].
const FILE_LINES: &str = "file_lines";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Config {
    /// The manifest the settings come from.
    pub source: Option<PathBuf>,
    /// Limits set in the configuration, by key (`parameters`, `file_lines`, …).
    pub limits: Vec<(String, Limit)>,
    pub accept: Vec<AcceptRule>,
    /// Entries that were left out, with the reason.
    pub problems: Vec<String>,
}

/// One `accept` entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AcceptRule {
    /// As written.
    pub text: String,
    pub path: Vec<String>,
    pub measures: Measures,
}

impl AcceptRule {
    fn parse(text: &str) -> Result<AcceptRule, String> {
        let (path, measures) = text
            .rsplit_once(':')
            .filter(|(p, _)| !p.ends_with(':'))
            .ok_or_else(|| format!("accept `{text}`: needs `path: measure, …`"))?;
        let path: Vec<String> = path
            .trim()
            .split("::")
            .map(|s| s.trim().to_string())
            .collect();
        if path.iter().any(String::is_empty) {
            return Err(format!("accept `{text}`: empty path segment"));
        }
        let mut set = Measures::default();
        for name in measures.split(',').map(str::trim) {
            match Measure::from_label(name) {
                Some(m) => set.insert(m),
                None => {
                    return Err(format!(
                        "accept `{text}`: unknown measure `{name}` (lines, complexity, nesting, parameters)"
                    ));
                }
            }
        }
        Ok(AcceptRule {
            text: text.to_string(),
            path,
            measures: set,
        })
    }

    /// Whether the rule names the function with path `qual_path`.
    pub fn matches(&self, qual_path: &str) -> bool {
        let segments: Vec<&str> = qual_path.split("::").collect();
        segments.len() >= self.path.len()
            && segments[segments.len() - self.path.len()..]
                .iter()
                .zip(&self.path)
                .all(|(s, p)| p == "*" || s == p)
    }
}

impl Config {
    /// Interprets the settings as read from `Cargo.toml`; what cannot be
    /// understood goes to [`Config::problems`].
    pub fn new(raw: &MaintainabilityConfig) -> Config {
        let mut config = Config {
            source: raw.source.clone(),
            problems: raw.problems.clone(),
            ..Config::default()
        };
        for text in &raw.accept {
            match AcceptRule::parse(text) {
                Ok(rule) => config.accept.push(rule),
                Err(problem) => config.problems.push(problem),
            }
        }
        for (key, target, max) in &raw.limits {
            if key == FILE_LINES || Measure::from_label(key).is_some() {
                config.limits.push((
                    key.clone(),
                    Limit {
                        target: *target,
                        max: *max,
                    },
                ));
            } else {
                config.problems.push(format!(
                    "limits.{key}: unknown measure (lines, complexity, nesting, parameters, file_lines)"
                ));
            }
        }
        config
    }

    /// `base` with the limits of the configuration.
    pub fn limits(&self, base: Limits) -> Limits {
        let mut limits = base;
        for (key, limit) in &self.limits {
            match Measure::from_label(key) {
                Some(Measure::Lines) => limits.fn_lines = *limit,
                Some(Measure::Complexity) => limits.complexity = *limit,
                Some(Measure::Nesting) => limits.nesting = *limit,
                Some(Measure::Params) => limits.params = *limit,
                None => limits.file_lines = *limit,
            }
        }
        limits
    }

    /// Measures accepted for the function with path `qual_path`.
    pub fn accepted(&self, qual_path: &str) -> Measures {
        let mut set = Measures::default();
        for rule in self.accept.iter().filter(|r| r.matches(qual_path)) {
            for m in rule.measures.iter() {
                set.insert(m);
            }
        }
        set
    }

    pub fn is_empty(&self) -> bool {
        self.limits.is_empty() && self.accept.is_empty() && self.problems.is_empty()
    }
}
