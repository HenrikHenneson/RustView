//! The maintainability of a project as JSON: every non-test function and every
//! file with its measures (not only those over a target), the limits, and the
//! score unrounded, so that runs and RustView versions can be compared and
//! recomputed by other tools.
//!
//! The layout is versioned by `format`; fields are only added within a format
//! version.

use rv_ir::Project;
use serde_json::{Value, json};

use super::{Config, Cycle, ExactScore, Level, Limit, Maintainability, Measure, Measures, Score};
use crate::locate::Loc;

/// Version of the JSON layout.
pub const FORMAT: u32 = 1;

/// JSON of `maintainability`, pretty-printed.
pub fn maintainability_json(project: &Project, m: &Maintainability) -> String {
    let loc = Loc::new(project);
    let limit = |l: Limit| json!({ "target": l.target, "limit": l.max });
    let name = loc
        .base
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let cycles =
        |list: &[Cycle]| -> Vec<Value> { list.iter().map(|c| cycle(project, c)).collect() };
    let out = json!({
        "format": FORMAT,
        "rustview": env!("CARGO_PKG_VERSION"),
        "project": name,
        "score": score(m.score(), m.exact_score(false)),
        "score_counting_accepted": score(m.score_counting_accepted(), m.exact_score(true)),
        "violations": m.violations(),
        "weights": { "functions": 0.6, "files": 0.2, "modules": 0.2 },
        "limits": {
            "lines": limit(m.limits.fn_lines),
            "complexity": limit(m.limits.complexity),
            "nesting": limit(m.limits.nesting),
            "parameters": limit(m.limits.params),
            "file_lines": limit(m.limits.file_lines),
        },
        "config": config(&loc, &m.config),
        "modules": m.modules,
        "functions": functions(&loc, m),
        "files": files(&loc, m),
        "cycles": cycles(&m.cycles),
        "possible_cycles": cycles(&m.possible_cycles),
    });
    let mut text = serde_json::to_string_pretty(&out).unwrap_or_default();
    text.push('\n');
    text
}

fn measures(set: Measures) -> Vec<&'static str> {
    set.iter().map(Measure::label).collect()
}

/// Every function with a body, worst first.
fn functions(loc: &Loc, m: &Maintainability) -> Vec<Value> {
    m.functions
        .iter()
        .map(|f| {
            let func = loc.project.function(f.f);
            json!({
                "path": func.qual_path,
                "file": loc.file(&func.name_span),
                "line": func.name_span.start.line,
                "lines": f.lines,
                "complexity": f.complexity,
                "nesting": f.nesting,
                "parameters": f.params,
                "level": level(m.fn_level(f)),
                "level_counting_accepted": level(f.level_counting_accepted(&m.limits)),
                "accepted_by_lint": measures(f.accepted_by_lint),
                "accepted_by_config": measures(f.accepted_by_config),
            })
        })
        .collect()
}

fn files(loc: &Loc, m: &Maintainability) -> Vec<Value> {
    m.files
        .iter()
        .map(|f| {
            json!({
                "file": loc.path(&loc.project.file(f.file).path),
                "lines": f.lines,
                "level": level(m.file_level(f)),
            })
        })
        .collect()
}

fn config(loc: &Loc, config: &Config) -> Value {
    json!({
        "source": config.source.as_ref().map(|p| loc.path(p)),
        "limits": config.limits.iter().map(|(k, _)| k).collect::<Vec<_>>(),
        "accept": config.accept.iter().map(|r| &r.text).collect::<Vec<_>>(),
        "problems": config.problems,
    })
}

fn cycle(project: &Project, c: &Cycle) -> Value {
    let modules: Vec<String> = c
        .modules
        .iter()
        .map(|&id| project.module(id).qual_name())
        .collect();
    json!({ "modules": modules, "links": c.links.len() })
}

fn level(l: Level) -> &'static str {
    match l {
        Level::Ok => "ok",
        Level::OverTarget => "over_target",
        Level::OverLimit => "over_limit",
    }
}

fn score(rounded: Score, exact: ExactScore) -> Value {
    json!({
        "total": rounded.total,
        "grade": rounded.grade().to_string(),
        "exact": {
            "total": exact.total,
            "functions": exact.functions,
            "files": exact.files,
            "modules": exact.modules,
        },
        "functions": rounded.functions,
        "files": rounded.files,
        "modules": rounded.modules,
    })
}
