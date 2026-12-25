//! The insights as JSON: everything the Markdown shows, without cutting the
//! lists, plus every file with its numbers. `format` is the version of the
//! layout; within one version fields are only added. Authors are counted,
//! not named.

use rv_ir::{ModuleId, Project};
use serde_json::{Value, json};

use super::{Insights, RiskKind};
use crate::locate::Loc;

/// Version of the JSON layout.
pub const FORMAT: u32 = 1;

pub fn insights_json(project: &Project, i: &Insights) -> String {
    let loc = Loc::new(project);
    let name = loc
        .base
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let counts: serde_json::Map<String, Value> = RiskKind::ALL
        .iter()
        .map(|&k| (k.label().to_string(), json!(i.count(k))))
        .collect();
    let out = json!({
        "format": FORMAT,
        "rustview": env!("CARGO_PKG_VERSION"),
        "project": name,
        "lines": i.lines(),
        "duplicated_lines": i.duplicated(),
        "risks": counts,
        "history": i.period.map(|p| json!({
            "days": p.days, "commits": p.commits, "authors": p.authors, "shallow": p.shallow,
        })),
        "files": files(&loc, i),
        "change_coupling": co_changes(&loc, i),
        "duplicates": duplicates(&loc, i),
        "functions": functions(&loc, i),
        "modules": modules(&loc, i),
        "packages": packages(&loc, i),
    });
    let mut text = serde_json::to_string_pretty(&out).unwrap_or_default();
    text.push('\n');
    text
}

fn files(loc: &Loc, i: &Insights) -> Vec<Value> {
    i.files
        .iter()
        .map(|f| {
            json!({
                "file": loc.path(&loc.project.file(f.file).path),
                "lines": f.lines,
                "complexity": f.complexity,
                "duplicated_lines": f.duplicated,
                "panics": f.panics,
                "unsafe": f.unsafe_blocks,
                "commits": f.churn.commits,
                "changed_lines": f.churn.lines,
                "authors": f.churn.authors,
                "heat": f.heat(),
            })
        })
        .collect()
}

fn co_changes(loc: &Loc, i: &Insights) -> Vec<Value> {
    let path = |f| loc.path(&loc.project.file(f).path);
    i.co_changes
        .iter()
        .map(|c| {
            json!({
                "files": [path(c.a), path(c.b)],
                "together": c.together,
                "degree": c.degree,
                "linked": c.linked,
            })
        })
        .collect()
}

fn duplicates(loc: &Loc, i: &Insights) -> Vec<Value> {
    i.duplicates
        .iter()
        .map(|d| {
            let places: Vec<Value> = d
                .places
                .iter()
                .map(|p| {
                    let func = loc.project.function(p.f);
                    json!({
                        "path": func.qual_path,
                        "file": loc.file(&func.name_span),
                        "first": p.first,
                        "last": p.last,
                    })
                })
                .collect();
            json!({ "tokens": d.tokens, "places": places })
        })
        .collect()
}

/// Functions with risky places.
fn functions(loc: &Loc, i: &Insights) -> Vec<Value> {
    i.risks
        .iter()
        .map(|r| {
            let func = loc.project.function(r.f);
            let sites: Vec<Value> = r
                .sites
                .iter()
                .map(|(line, kind)| json!({ "line": line, "kind": kind.label() }))
                .collect();
            json!({
                "path": func.qual_path,
                "file": loc.file(&func.name_span),
                "risks": sites,
            })
        })
        .collect()
}

fn modules(loc: &Loc, i: &Insights) -> Vec<Value> {
    let names = |list: &[ModuleId]| -> Vec<String> {
        list.iter()
            .map(|&m| loc.project.module(m).qual_name())
            .collect()
    };
    i.modules
        .iter()
        .map(|m| {
            json!({
                "module": loc.project.module(m.module).qual_name(),
                "called_by": names(&m.callers),
                "calls": names(&m.callees),
                "instability": m.instability(),
                "hub": m.is_hub(),
            })
        })
        .collect()
}

fn packages(loc: &Loc, i: &Insights) -> Vec<Value> {
    i.packages
        .iter()
        .map(|p| {
            json!({
                "package": loc.project.packages[p.package].name,
                "lines": p.lines,
                "tests": p.test_fns,
                "panics": p.panics,
            })
        })
        .collect()
}
