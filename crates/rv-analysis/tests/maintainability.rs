//! Maintainability: measures of functions, module cycles and the score.

use rv_analysis::maintainability::{
    Level, Limit, Limits, Maintainability, Measure, complexity, nesting,
};
use rv_analysis::{CallGraph, maintainability_report};

fn body_of(src: &str) -> rv_ir::Body {
    let p = rv_syn::load_str(src);
    p.functions[0].body.clone().expect("body")
}

#[test]
fn flat_code_has_no_complexity() {
    let body = body_of("fn f(a: u32) -> u32 { let b = a + 1; let c = b * 2; c }");
    assert_eq!(complexity(&body), 0);
    assert_eq!(nesting(&body), 0);
}

#[test]
fn branches_count_more_the_deeper_they_are() {
    // for: 1, if inside it: 2 (+1 for the else), match inside the if: 3.
    let body = body_of(
        "fn f(v: Vec<u32>) {
            for x in v {
                if x > 1 {
                    match x { 2 => a(), _ => b() }
                } else {
                    c();
                }
            }
        }",
    );
    assert_eq!(complexity(&body), 1 + 3 + 3);
    assert_eq!(nesting(&body), 3);
}

#[test]
fn closures_deepen_but_do_not_count() {
    let body = body_of("fn f() { run(|| { if x() { y(); } }); }");
    assert_eq!(complexity(&body), 2);
    assert_eq!(nesting(&body), 2);
}

#[test]
fn limit_levels() {
    let limit = Limit { target: 4, max: 6 };
    assert_eq!(limit.level(4), Level::Ok);
    assert_eq!(limit.level(5), Level::OverTarget);
    assert_eq!(limit.level(6), Level::OverTarget);
    assert_eq!(limit.level(7), Level::OverLimit);
}

const CYCLE: &str = "
mod a {
    pub fn start() { crate::b::step(); }
    pub fn end() {}
}
mod b {
    pub fn step() { crate::a::end(); crate::c::leaf(); }
}
mod c {
    pub fn leaf() {}
}
fn many(a: u8, b: u8, c: u8, d: u8, e: u8, f: u8, g: u8, h: u8) {}
";

#[test]
fn finds_module_cycles_and_their_links() {
    let p = rv_syn::load_str(CYCLE);
    let maintainability = Maintainability::new(&p, &CallGraph::new(&p));
    assert_eq!(maintainability.cycles.len(), 1);
    let names: Vec<String> = maintainability.cycles[0]
        .modules
        .iter()
        .map(|&m| p.module(m).qual_name())
        .collect();
    assert_eq!(names, ["snippet::a", "snippet::b"]);
    assert_eq!(maintainability.cycles[0].links.len(), 2);
    assert_eq!(maintainability.modules_in_cycles(), 2);
}

#[test]
fn score_and_report() {
    let p = rv_syn::load_str(CYCLE);
    let maintainability = Maintainability::new(&p, &CallGraph::new(&p));
    let worst = maintainability.functions[0];
    assert_eq!(p.function(worst.f).name, "many");
    assert_eq!(worst.value(Measure::Params), 8);
    assert_eq!(maintainability.fn_level(&worst), Level::OverLimit);
    // One function over a limit and one cycle.
    assert_eq!(maintainability.violations(), 2);
    let score = maintainability.score();
    assert!(score.functions < 100 && score.modules < 100, "{score:?}");
    assert_eq!(score.files, 100);

    let text = maintainability_report(&p, &maintainability);
    for expected in [
        "# RustView maintainability",
        "### Over a limit (1)",
        "`snippet::many` (snippet.rs:12): 1 lines, **8 parameters**",
        "- `snippet::a`, `snippet::b`",
        "`snippet::a` → `snippet::b`: 1 call, e.g. snippet.rs:3 in `start`",
    ] {
        assert!(text.contains(expected), "missing `{expected}` in:\n{text}");
    }
}

/// Lines of the only file of `src`, as the file measure counts them.
fn file_lines(src: &str) -> u32 {
    let p = rv_syn::load_str(src);
    let maintainability = Maintainability::new(&p, &CallGraph::new(&p));
    assert_eq!(maintainability.files.len(), 1);
    maintainability.files[0].lines
}

#[test]
fn file_length_is_the_same_with_tests_inline_or_in_their_own_file() {
    let code = "pub fn f() -> u32 {\n    1\n}\n\n";
    let inline = format!(
        "{code}#[cfg(test)]\nmod tests {{\n    use super::*;\n\n    #[test]\n    \
         fn one() {{\n        assert_eq!(f(), 1);\n    }}\n}}\n"
    );
    let own_file = format!("{code}#[cfg(test)]\nmod tests;\n");
    assert_eq!(inline.lines().count(), 13);
    assert_eq!(file_lines(code), 4);
    assert_eq!(file_lines(&inline), 4);
    assert_eq!(file_lines(&own_file), 4);
}

#[test]
fn file_length_leaves_out_every_test_only_item() {
    let src = "
#[cfg(test)]
use std::collections::HashMap;

pub struct S;

impl S {
    pub fn f(&self) {}

    /// Only for tests.
    #[cfg(test)]
    fn probe(&self) -> u32 {
        1
    }
}

#[cfg(not(test))]
pub fn real() {}

#[test]
fn free_test() {
    S.f();
}

mod inner {
    #[cfg(all(test, unix))]
    mod tests {
        #[test]
        fn nested() {}
    }
}
";
    // 2 (use) + 5 (probe) + 4 (free_test) + 5 (inner::tests) of 31 lines.
    assert_eq!(src.lines().count(), 31);
    assert_eq!(file_lines(src), 31 - 16);
}

#[test]
fn clean_code_scores_full() {
    let p = rv_syn::load_str("fn main() { helper(); }\nfn helper() {}");
    let maintainability = Maintainability::with_limits(&p, &CallGraph::new(&p), Limits::default());
    assert_eq!(maintainability.violations(), 0);
    assert_eq!(maintainability.score().total, 100);
    assert_eq!(maintainability.score().grade(), 'A');
    assert!(maintainability_report(&p, &maintainability).contains("None: no group"));
}
