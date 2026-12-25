//! Comparing with an earlier state: `--baseline old.json`, an output of
//! `--maintainability --format json`. A project with old findings can then
//! be kept from getting worse without having to fix all of them first.

use std::collections::{BTreeSet, HashMap};
use std::fmt::Write;

use rv_ir::Project;
use serde_json::Value;

use super::{Cycle, Level, Maintainability, Measure};
use crate::locate::Loc;

/// The state compared with.
pub struct Baseline {
    score: u64,
    /// Values by file and function; several of the same path in source order.
    functions: HashMap<(String, String), Vec<HashMap<&'static str, u64>>>,
    files: HashMap<String, u64>,
    cycles: Vec<BTreeSet<String>>,
}

/// What changed since the [`Baseline`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Comparison {
    pub score_before: u64,
    pub score_now: u64,
    /// Findings over a limit that are new or have grown, one line each.
    pub regressions: Vec<String>,
    /// Findings over a limit the baseline has as well, not larger now.
    pub known: usize,
}

impl Baseline {
    /// Reads the JSON of `--maintainability --format json`.
    pub fn parse(text: &str) -> Result<Baseline, String> {
        let json: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        if json["format"].as_u64() != Some(u64::from(super::json::FORMAT)) {
            return Err("not an output of `--maintainability --format json`".into());
        }
        let list = |key: &str| json[key].as_array().cloned().unwrap_or_default();
        let text = |v: &Value| v.as_str().unwrap_or_default().to_string();

        let mut listed = list("functions");
        listed.sort_by_key(|f| f["line"].as_u64());
        let mut functions: HashMap<_, Vec<_>> = HashMap::new();
        for f in &listed {
            let values = Measure::ALL
                .into_iter()
                .map(|m| (m.label(), f[m.label()].as_u64().unwrap_or(0)))
                .collect();
            let key = (text(&f["file"]), text(&f["path"]));
            functions.entry(key).or_default().push(values);
        }
        Ok(Baseline {
            score: json["score"]["total"].as_u64().unwrap_or(0),
            functions,
            files: list("files")
                .iter()
                .map(|f| (text(&f["file"]), f["lines"].as_u64().unwrap_or(0)))
                .collect(),
            cycles: list("cycles")
                .iter()
                .map(|c| {
                    c["modules"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(text)
                        .collect()
                })
                .collect(),
        })
    }

    /// Compares by the limits that hold now. A function that was moved to
    /// another file or renamed counts as new.
    pub fn compare(&self, project: &Project, now: &Maintainability) -> Comparison {
        let mut found = Comparison {
            score_before: self.score,
            score_now: u64::from(now.score().total),
            ..Comparison::default()
        };
        self.functions(&Loc::new(project), now, &mut found);
        self.files(&Loc::new(project), now, &mut found);
        for c in &now.cycles {
            let before = self.cycles.iter().any(|b| *b == names(project, c));
            let names: Vec<String> = names(project, c).into_iter().collect();
            found.add(before, || {
                format!("module cycle `{}`: new", names.join("`, `"))
            });
        }
        found
    }

    fn functions(&self, loc: &Loc, now: &Maintainability, found: &mut Comparison) {
        let mut listed: Vec<_> = now.functions.iter().collect();
        listed.sort_by_key(|f| loc.project.function(f.f).name_span.start);
        let mut seen: HashMap<(String, String), usize> = HashMap::new();
        for f in listed {
            let func = loc.project.function(f.f);
            let key = (loc.file(&func.name_span), func.qual_path.clone());
            let nth = seen.entry(key.clone()).or_default();
            let before = self.functions.get(&key).and_then(|all| all.get(*nth));
            *nth += 1;
            for m in Measure::ALL {
                let value = f.value(m);
                let limit = now.limits.of(m);
                if f.accepted().contains(m) || limit.level(value) != Level::OverLimit {
                    continue;
                }
                let old = before.map_or(0, |b| b[m.label()]);
                found.add(old >= u64::from(value), || {
                    let was = before.map_or("new function".into(), |_| format!("was {old}"));
                    let what = m.label();
                    format!(
                        "{}: {what} {value} ({was}, limit {})",
                        loc.func(f.f),
                        limit.max
                    )
                });
            }
        }
    }

    fn files(&self, loc: &Loc, now: &Maintainability, found: &mut Comparison) {
        for f in &now.files {
            if now.file_level(f) != Level::OverLimit {
                continue;
            }
            let path = loc.path(&loc.project.file(f.file).path);
            let old = self.files.get(&path).copied().unwrap_or(0);
            found.add(old >= u64::from(f.lines), || {
                format!(
                    "{path}:1: {} lines (was {old}, limit {})",
                    f.lines, now.limits.file_lines.max
                )
            });
        }
    }
}

fn names(project: &Project, cycle: &Cycle) -> BTreeSet<String> {
    let name = |&m| project.module(m).qual_name();
    cycle.modules.iter().map(name).collect()
}

impl Comparison {
    fn add(&mut self, known: bool, text: impl FnOnce() -> String) {
        if known {
            self.known += 1;
        } else {
            self.regressions.push(text());
        }
    }

    /// A section to append to the Markdown report.
    pub fn markdown(&self) -> String {
        let mut out = String::from("\n## Compared with the baseline\n\n");
        let _ = writeln!(
            out,
            "Score {} → {}. {} new or grown finding(s) over a limit, {} known measure(s) and cycle(s) not worse than in the baseline.\n",
            self.score_before,
            self.score_now,
            self.regressions.len(),
            self.known
        );
        for r in &self.regressions {
            let _ = writeln!(out, "- {r}");
        }
        out
    }
}
