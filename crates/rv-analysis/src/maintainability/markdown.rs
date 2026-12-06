//! The maintainability findings of a project as Markdown, worst findings first, every one
//! with a `file:line`.

use std::fmt::Write;

use rv_ir::{ModuleId, Project};

use super::{Cycle, FileMeasures, FnMeasures, Level, Limit, Maintainability, Measure, Shares};
use crate::locate::Loc;

/// Functions or files listed per level.
const MAX_LIST: usize = 25;
/// Links listed per cycle.
const MAX_LINKS: usize = 6;

/// Markdown report of `maintainability`.
pub fn maintainability_report(project: &Project, maintainability: &Maintainability) -> String {
    let mut w = Writer {
        loc: Loc::new(project),
        maintainability,
        out: String::new(),
    };
    w.header();
    w.limits();
    w.functions();
    w.accepted();
    w.files();
    w.cycles();
    w.config();
    w.out
}

struct Writer<'a> {
    loc: Loc<'a>,
    maintainability: &'a Maintainability,
    out: String,
}

impl Writer<'_> {
    fn line(&mut self, text: impl AsRef<str>) {
        self.out.push_str(text.as_ref());
        self.out.push('\n');
    }

    fn header(&mut self) {
        let name = self
            .loc
            .base
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let score = self.maintainability.score();
        self.line(format!("# RustView maintainability: {name}"));
        self.line("");
        self.line(format!(
            "**Score {} / 100 (grade {})** — functions {}, files {}, modules {}. \
             {} finding{} over a limit.",
            score.total,
            score.grade(),
            score.functions,
            score.files,
            score.modules,
            self.maintainability.violations(),
            plural(self.maintainability.violations()),
        ));
        self.line("");
        let accepted = self.maintainability.accepted();
        if !accepted.is_empty() {
            let counting = self.maintainability.score_counting_accepted();
            self.line(format!(
                "Accepted findings of {} function{} are left out (see *Accepted*); \
                 counting them, the score is {} (grade {}).",
                accepted.len(),
                plural(accepted.len()),
                counting.total,
                counting.grade(),
            ));
            self.line("");
        }
        self.line(
            "The score is the share of code within the targets below: code between \
             target and limit counts half, code over a limit not at all. Functions \
             weigh 60 %, files 20 %, modules outside of call cycles 20 %. Measured \
             on the syntax only; test code is not included.",
        );
        self.line("");
    }

    fn limits(&mut self) {
        let l = self.maintainability.limits;
        self.line("| measure | target | limit |");
        self.line("|---|---|---|");
        let rows = [
            ("function length (lines of the body)", l.fn_lines),
            (
                "function complexity (branches and loops, weighted by nesting)",
                l.complexity,
            ),
            ("nesting depth (structures inside each other)", l.nesting),
            ("parameters (without `self`)", l.params),
            ("file length (lines)", l.file_lines),
        ];
        for (name, Limit { target, max }) in rows {
            self.line(format!("| {name} | {target} | {max} |"));
        }
        self.line("| modules calling each other in a cycle | 0 | 0 |");
        self.line("");
        let config = &self.maintainability.config;
        if !config.limits.is_empty() {
            let keys: Vec<String> = config
                .limits
                .iter()
                .map(|(k, _)| format!("`{k}`"))
                .collect();
            let from = config
                .source
                .as_ref()
                .map(|p| self.loc.path(p))
                .unwrap_or_else(|| "the configuration".into());
            self.line(format!("Limits of {} from {from}.", keys.join(", ")));
            self.line("");
        }
    }

    /// Functions whose measures over a target are accepted, and by what.
    fn accepted(&mut self) {
        let h = self.maintainability;
        let found = h.accepted();
        if found.is_empty() {
            return;
        }
        self.line(format!("### Accepted ({})", found.len()));
        self.line("");
        self.line(
            "Over a target, but marked as deliberate: by the matching Clippy lint in \
             `#[allow(..)]` / `#[expect(..)]` on the function or its block, or by an \
             `accept` entry in Cargo.toml. Not counted in the score or by `--gate`.",
        );
        self.line("");
        for f in found.iter().take(MAX_LIST) {
            let mut text = self.function_with(f, true);
            let mut by = Vec::new();
            for m in f.accepted_findings(&h.limits).iter() {
                if f.accepted_by_lint.contains(m) {
                    by.push(format!("`{}`", m.lint()));
                } else if let Some(rule) = h.config.accept.iter().find(|r| {
                    r.measures.contains(m) && r.matches(&self.loc.project.function(f.f).qual_path)
                }) {
                    by.push(format!("accept `{}`", rule.text));
                }
            }
            by.dedup();
            let _ = write!(text, " — {}", by.join(", "));
            self.line(text);
        }
        self.more(found.len());
        self.line("");
    }

    /// Problems with the configuration and `accept` entries that name no function.
    fn config(&mut self) {
        let h = self.maintainability;
        let unused: Vec<&str> = h
            .config
            .accept
            .iter()
            .filter(|r| {
                !h.functions
                    .iter()
                    .any(|f| r.matches(&self.loc.project.function(f.f).qual_path))
            })
            .map(|r| r.text.as_str())
            .collect();
        if h.config.problems.is_empty() && unused.is_empty() {
            return;
        }
        self.line("");
        self.line("## Configuration");
        self.line("");
        for p in &h.config.problems {
            self.line(format!("- left out: {p}"));
        }
        for u in unused {
            self.line(format!("- accept `{u}` names no function"));
        }
    }

    fn shares(&mut self, what: &str, count: usize, shares: Shares) {
        self.line(format!(
            "{count} {what}, {} lines: {} % within the targets, {} % over a target, \
             {} % over a limit.",
            shares.total(),
            shares.percent(shares.ok),
            shares.percent(shares.over_target),
            shares.percent(shares.over_limit),
        ));
        self.line("");
    }

    fn functions(&mut self) {
        let h = self.maintainability;
        self.line("## Functions");
        self.line("");
        self.shares("functions", h.functions.len(), h.fn_shares());
        for (level, title) in [
            (Level::OverLimit, "Over a limit"),
            (Level::OverTarget, "Over a target"),
        ] {
            let found: Vec<&FnMeasures> = h
                .functions
                .iter()
                .filter(|f| h.fn_level(f) == level)
                .collect();
            if found.is_empty() {
                continue;
            }
            self.line(format!("### {title} ({})", found.len()));
            self.line("");
            for f in found.iter().take(MAX_LIST) {
                let text = self.function(f);
                self.line(text);
            }
            self.more(found.len());
            self.line("");
        }
    }

    /// One function with its measures; what is over a limit is bold, what
    /// is within the target is left out, and so are accepted measures.
    fn function(&self, f: &FnMeasures) -> String {
        self.function_with(f, false)
    }

    /// As [`Writer::function`]; with `accepted` the accepted measures are shown.
    fn function_with(&self, f: &FnMeasures, accepted: bool) -> String {
        let mut text = format!("- {}:", self.loc.func(f.f));
        let mut first = true;
        for m in Measure::ALL {
            let value = f.value(m);
            let level = self.maintainability.limits.of(m).level(value);
            if (level == Level::Ok || (!accepted && f.accepted().contains(m)))
                && m != Measure::Lines
            {
                continue;
            }
            let sep = if std::mem::replace(&mut first, false) {
                " "
            } else {
                ", "
            };
            let shown = match m {
                Measure::Lines => format!("{value} lines"),
                Measure::Params => format!("{value} parameters"),
                _ => format!("{} {value}", m.label()),
            };
            let _ = match level {
                Level::OverLimit => write!(text, "{sep}**{shown}**"),
                _ => write!(text, "{sep}{shown}"),
            };
        }
        text
    }

    fn more(&mut self, total: usize) {
        if total > MAX_LIST {
            self.line(format!("- … {} more", total - MAX_LIST));
        }
    }

    fn files(&mut self) {
        let h = self.maintainability;
        self.line("## Files");
        self.line("");
        self.shares("files", h.files.len(), h.file_shares());
        let long: Vec<&FileMeasures> = h
            .files
            .iter()
            .filter(|f| h.file_level(f) != Level::Ok)
            .collect();
        for f in long.iter().take(MAX_LIST) {
            let path = self.loc.path(&self.loc.project.file(f.file).path);
            let lines = match h.file_level(f) {
                Level::OverLimit => format!("**{} lines**", f.lines),
                _ => format!("{} lines", f.lines),
            };
            self.line(format!("- {path}: {lines}"));
        }
        self.more(long.len());
        if !long.is_empty() {
            self.line("");
        }
    }

    fn module(&self, m: ModuleId) -> String {
        format!("`{}`", self.loc.project.module(m).qual_name())
    }

    fn cycles(&mut self) {
        let h = self.maintainability;
        self.line("## Module cycles");
        self.line("");
        if h.cycles.is_empty() {
            self.line(format!(
                "None: no group of the {} modules calls each other in a cycle.",
                h.modules
            ));
        } else {
            self.line(
                "Modules that reach each other through calls can only be understood and \
                 changed together. Links are listed with the fewest call sites first: \
                 removing those (moving the called function, or passing the value in) \
                 is usually the cheapest way to break the cycle.",
            );
            self.line("");
            for c in &h.cycles {
                self.cycle(c, "call");
            }
        }
        self.possible_cycles();
    }

    /// Groups that are a cycle only through guessed calls: to be checked by
    /// the reader, not counted.
    fn possible_cycles(&mut self) {
        let h = self.maintainability;
        if h.possible_cycles.is_empty() {
            return;
        }
        self.line("");
        self.line(format!("### Possible cycles ({})", h.possible_cycles.len()));
        self.line("");
        self.line(
            "Not counted in the score or by `--gate`: these modules only form a cycle \
             through method calls whose receiver type is not known and that were \
             matched to the only project method of that name. If the receiver is a \
             type of a dependency, there is no such call.",
        );
        self.line("");
        for c in &h.possible_cycles {
            self.cycle(c, "guessed call");
        }
    }

    /// A group with its links; `call` names what a link consists of.
    fn cycle(&mut self, c: &Cycle, call: &str) {
        let names: Vec<String> = c.modules.iter().map(|&m| self.module(m)).collect();
        self.line(format!("- {}", names.join(", ")));
        for link in c.links.iter().take(MAX_LINKS) {
            let (f, node) = link.calls[0];
            self.line(format!(
                "  - {} → {}: {} {call}{}, e.g. {} in `{}`",
                self.module(link.from),
                self.module(link.to),
                link.calls.len(),
                plural(link.calls.len()),
                self.loc.node(f, node),
                self.loc.project.function(f).name,
            ));
        }
        if c.links.len() > MAX_LINKS {
            self.line(format!("  - … {} more links", c.links.len() - MAX_LINKS));
        }
    }
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}
