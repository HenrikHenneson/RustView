//! The insights as Markdown, every finding with a `file:line`.

use rv_ir::{FileId, ModuleId, Project};

use super::{
    Duplicate, FnRisks, HUB, Insights, MAX_COMMIT_FILES, MIN_LINES, MIN_TOGETHER, MIN_TOKENS,
    ModuleCoupling, RiskKind,
};
use crate::locate::Loc;

/// Entries listed per section.
const MAX_LIST: usize = 12;
/// Modules named per side of a hub.
const MAX_NAMES: usize = 6;

pub fn insights_report(project: &Project, insights: &Insights) -> String {
    let mut w = Writer {
        loc: Loc::new(project),
        insights,
        out: String::new(),
    };
    w.header();
    w.hot_spots();
    w.co_changes();
    w.duplicates();
    w.risks();
    w.hubs();
    w.tests();
    w.out
}

struct Writer<'a> {
    loc: Loc<'a>,
    insights: &'a Insights,
    out: String,
}

impl Writer<'_> {
    fn line(&mut self, text: impl AsRef<str>) {
        self.out.push_str(text.as_ref());
        self.out.push('\n');
    }

    /// A heading, a paragraph and a blank line.
    fn section(&mut self, title: &str, text: &str) {
        self.line(format!("\n## {title}\n"));
        self.line(text);
        self.line("");
    }

    fn more(&mut self, total: usize) {
        if total > MAX_LIST {
            self.line(format!("- … {} more", total - MAX_LIST));
        }
    }

    fn file(&self, file: FileId) -> String {
        self.loc.path(&self.loc.project.file(file).path)
    }

    fn modules(&self, modules: &[ModuleId]) -> String {
        let mut names: Vec<String> = modules
            .iter()
            .take(MAX_NAMES)
            .map(|&m| format!("`{}`", self.loc.project.module(m).qual_name()))
            .collect();
        if modules.len() > MAX_NAMES {
            names.push(format!("… {} more", modules.len() - MAX_NAMES));
        }
        names.join(", ")
    }

    fn header(&mut self) {
        let i = self.insights;
        let name = self
            .loc
            .base
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.line(format!("# RustView insights: {name}\n"));
        self.line(
            "Places to look at first, from the code and its history. They count neither for \
             the maintainability score nor for `--gate`. Test code is not included.\n",
        );
        self.line("| | |");
        self.line("|---|---|");
        self.line(format!("| lines of code | {} |", i.lines()));
        self.line(format!(
            "| duplicated | {:.1} % ({} lines) |",
            i.duplicated_percent(),
            i.duplicated()
        ));
        for kind in RiskKind::ALL {
            self.line(format!("| {} | {} |", kind.label(), i.count(kind)));
        }
        if let Some(p) = i.period {
            self.line(format!(
                "| history | {} commits by {} author{} in the {} days before the latest one |",
                p.commits,
                p.authors,
                if p.authors == 1 { "" } else { "s" },
                p.days
            ));
        }
    }

    fn hot_spots(&mut self) {
        let i = self.insights;
        let Some(period) = i.period else {
            self.section(
                "Hot spots",
                "No git history found; hot spots and change coupling need one.",
            );
            return;
        };
        self.section(
            "Hot spots",
            "Complex code that changes often: the complexity of the file's functions times \
             the commits that changed it. Simplifying these files pays off first; a complex \
             file nobody touches can wait.",
        );
        if period.shallow {
            self.line("The repository is a shallow clone: older commits are missing.\n");
        }
        let found: Vec<_> = i.hot_spots().collect();
        if found.is_empty() {
            self.line("None.");
            return;
        }
        self.line("| file | complexity | commits | lines changed | lines |");
        self.line("|---|---|---|---|---|");
        for f in found.iter().take(MAX_LIST) {
            self.line(format!(
                "| {}:1 | {} | {} | {} | {} |",
                self.file(f.file),
                f.complexity,
                f.churn.commits,
                f.churn.lines,
                f.lines
            ));
        }
    }

    fn co_changes(&mut self) {
        let i = self.insights;
        if i.period.is_none() {
            return;
        }
        self.section(
            "Files that change together",
            &format!(
                "Changed in the same commit at least {MIN_TOGETHER} times and in at least half \
                 of their commits (commits with more than {MAX_COMMIT_FILES} files left out). \
                 Where neither calls or names the other, the code does not show why they belong \
                 together: a shared format, a copy, or a rule kept in two places."
            ),
        );
        if i.co_changes.is_empty() {
            self.line("None.");
        }
        for c in i.co_changes.iter().take(MAX_LIST) {
            self.line(format!(
                "- {}:1 and {}:1: {} times, {:.0} %{}",
                self.file(c.a),
                self.file(c.b),
                c.together,
                c.degree * 100.0,
                if c.linked {
                    ""
                } else {
                    ", **neither calls or names the other**"
                }
            ));
        }
        self.more(i.co_changes.len());
    }

    fn duplicates(&mut self) {
        let found = &self.insights.duplicates;
        self.section(
            "Duplicated code",
            &format!(
                "The same tokens in function bodies, at least {MIN_TOKENS} of them over \
                 {MIN_LINES} lines; layout, comments and the values of literals do not \
                 matter, names do."
            ),
        );
        if found.is_empty() {
            self.line("None.");
        }
        for d in found.iter().take(MAX_LIST) {
            self.duplicate(d);
        }
        self.more(found.len());
    }

    fn duplicate(&mut self, d: &Duplicate) {
        self.line(format!(
            "- {} lines, {} times:",
            d.places[0].lines(),
            d.places.len()
        ));
        for p in &d.places {
            let func = self.loc.project.function(p.f);
            self.line(format!(
                "  - `{}` ({}:{}), {} lines",
                func.qual_path,
                self.loc.file(&func.name_span),
                p.first,
                p.lines()
            ));
        }
    }

    fn risks(&mut self) {
        let i = self.insights;
        self.section(
            "Panics and unsafe code",
            "Where a function can end its thread: `unwrap`, `expect`, `panic!`, `todo!`. An \
             `expect` or `unreachable!` that states an invariant is fine; on input, files or \
             devices an error should be returned. `lock().unwrap()`, `assert!` and indexing are \
             not counted.",
        );
        let panics: Vec<&FnRisks> = i.risks.iter().filter(|r| r.panics() > 0).collect();
        for r in panics.iter().take(MAX_LIST) {
            let kinds: Vec<String> = RiskKind::ALL
                .iter()
                .filter(|k| k.panics() && r.count(**k) > 0)
                .map(|&k| format!("{} {}", r.count(k), k.label()))
                .collect();
            self.line(format!("- {}: {}", self.loc.func(r.f), kinds.join(", ")));
        }
        self.more(panics.len());
        if panics.is_empty() {
            self.line("No panics.");
        }
        self.unexplained();
    }

    /// `unsafe` blocks without a `// SAFETY:` comment.
    fn unexplained(&mut self) {
        let missing: Vec<String> = self
            .insights
            .risks
            .iter()
            .flat_map(|r| r.sites.iter().map(move |s| (r.f, s)))
            .filter(|(_, (_, kind))| *kind == RiskKind::UnexplainedUnsafe)
            .map(|(f, (line, _))| {
                let func = self.loc.project.function(f);
                let file = self.loc.file(&func.name_span);
                format!("- `{}` ({file}:{line})", func.qual_path)
            })
            .collect();
        if missing.is_empty() {
            return;
        }
        self.line(format!(
            "\n### `unsafe` without a `// SAFETY:` comment ({})\n",
            missing.len()
        ));
        for m in missing.iter().take(MAX_LIST) {
            self.line(m);
        }
        self.more(missing.len());
    }

    fn hubs(&mut self) {
        let hubs: Vec<&ModuleCoupling> = self.insights.hubs().collect();
        self.section(
            "Hub modules",
            &format!(
                "Called by at least {HUB} modules and calling at least {HUB}: changes here \
                 reach far, and changes elsewhere arrive here. Instability is the share of \
                 outgoing dependencies (0: only used, 1: only using). Calls only, not types."
            ),
        );
        if hubs.is_empty() {
            self.line("None.");
        }
        for m in hubs.iter().take(MAX_LIST) {
            self.line(format!(
                "- {}: called by {}, calls {}, instability {:.2}",
                self.modules(&[m.module]),
                m.callers.len(),
                m.callees.len(),
                m.instability()
            ));
            self.line(format!("  - called by {}", self.modules(&m.callers)));
            self.line(format!("  - calls {}", self.modules(&m.callees)));
        }
        self.more(hubs.len());
    }

    fn tests(&mut self) {
        self.section(
            "Tests",
            "`#[test]` functions per 1000 lines of code. It says where tests are missing, not \
             whether the others are good.",
        );
        self.line("| package | lines | tests | per 1000 lines | panics per 1000 lines |");
        self.line("|---|---|---|---|---|");
        for p in &self.insights.packages {
            let per = |n: u32| 1000.0 * n as f32 / p.lines as f32;
            self.line(format!(
                "| `{}` | {} | {} | {:.1} | {:.1} |",
                self.loc.project.packages[p.package].name,
                p.lines,
                p.test_fns,
                per(p.test_fns),
                per(p.panics)
            ));
        }
    }
}
