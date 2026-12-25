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
    /// Per measure the values of the functions with the same file and path
    /// (`T::from` of several impls), the largest first.
    functions: HashMap<(String, String), HashMap<&'static str, Vec<u64>>>,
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

        let mut functions: HashMap<_, HashMap<_, Vec<u64>>> = HashMap::new();
        for f in &list("functions") {
            let values = functions
                .entry((text(&f["file"]), text(&f["path"])))
                .or_default();
            for m in Measure::ALL {
                let value = f[m.label()].as_u64().unwrap_or(0);
                values.entry(m.label()).or_default().push(value);
            }
        }
        for values in functions.values_mut().flat_map(HashMap::values_mut) {
            values.sort_unstable_by_key(|&v| std::cmp::Reverse(v));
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
            let modules = names(project, c);
            // One that lost modules is still the known one.
            let known = self.cycles.iter().any(|b| modules.is_subset(b));
            found.add(known, || {
                let modules: Vec<String> = modules.into_iter().collect();
                format!("module cycle `{}`: new or grown", modules.join("`, `"))
            });
        }
        found
    }

    /// Functions of the same path are compared by size, the largest with the
    /// largest: their order in the file changes with every one added.
    fn functions(&self, loc: &Loc, now: &Maintainability, found: &mut Comparison) {
        for m in Measure::ALL {
            let mut listed: Vec<_> = now.functions.iter().collect();
            listed.sort_by_key(|f| (std::cmp::Reverse(f.value(m)), f.f));
            let mut seen: HashMap<(String, String), usize> = HashMap::new();
            for f in listed {
                let value = f.value(m);
                let limit = now.limits.of(m);
                if limit.level(value) != Level::OverLimit {
                    break;
                }
                let func = loc.project.function(f.f);
                let key = (loc.file(&func.name_span), func.qual_path.clone());
                let before = self.functions.get(&key).map(|all| &all[m.label()]);
                let nth = seen.entry(key).or_default();
                let old = before.and_then(|values| values.get(*nth)).copied();
                *nth += 1;
                if f.accepted().contains(m) {
                    continue;
                }
                found.add(old >= Some(u64::from(value)), || {
                    let was = old.map_or("new function".into(), |old| format!("was {old}"));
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
