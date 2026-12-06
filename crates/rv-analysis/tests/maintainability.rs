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

/// The rules as the README states them, one case per rule.
#[test]
fn complexity_rules_of_the_readme() {
    let cases = [
        // `let … else` is 1 at any level (for: 1); what is inside its
        // block is one level deeper (if: 1 + 2).
        (
            "fn f(v: Vec<Option<u32>>) { for x in v { let Some(y) = x else { continue; }; } }",
            1 + 1,
        ),
        (
            "fn f(v: Vec<Option<u32>>) {
                for x in v { let Some(y) = x else { if a() { b(); } continue; }; }
            }",
            1 + 1 + 3,
        ),
        // Every further `else if` / `else` is 1.
        ("fn f() { if a() { } else if b() { } else { } }", 3),
        (
            "fn f() { while let Some(x) = it() { if let Some(y) = x { } } }",
            1 + 2,
        ),
        // A labelled `break` / `continue` is 1, an unlabelled one nothing.
        ("fn f() { 'a: loop { loop { break; } } }", 1 + 2),
        ("fn f() { 'a: loop { loop { break 'a; } } }", 1 + 2 + 1),
        ("fn f() { 'a: loop { loop { continue 'a; } } }", 1 + 2 + 1),
        (
            "fn f() { 'a: loop { match x() { 1 => break 'a, _ => {} } } }",
            1 + 2 + 1,
        ),
        // A `match` is 1 plus its level whatever the number of arms; guards,
        // `?`, `&&` / `||` and `matches!` are nothing.
        (
            "fn f(a: u32) -> u32 { match a { 1 => 1, 2 => 2, 3 => 3, 4 => 4, _ => 0 } }",
            1,
        ),
        (
            "fn f(a: u32) { match a { x if x > 1 && x < 4 => {}, _ => {} } }",
            1,
        ),
        (
            "fn f(a: Option<u32>) -> Option<u32> {
                let b = a?;
                let c = b > 1 && b < 5 || b == 9;
                let d = matches!(a, Some(1) | Some(2));
                Some(b)
            }",
            0,
        ),
        // Blocks are nothing and do not deepen the level.
        ("fn f() { { if a() { } } unsafe { if a() { } } }", 1 + 1),
        // `async` blocks deepen it like closures.
        ("fn f() { let t = async { if x() { y(); } }; }", 2),
    ];
    for (src, expected) in cases {
        assert_eq!(complexity(&body_of(src)), expected, "{src}");
    }
}

#[test]
fn only_closures_with_a_block_or_a_branch_as_body_deepen() {
    let cases = [
        (
            "fn f(v: Vec<u32>) { let w: Vec<u32> = v.iter().map(|x| x + 1).collect(); }",
            0,
        ),
        ("fn f() { run(|| if x() { y() }); }", 2),
        // The outer closure is an expression (a call), the inner one a block.
        (
            "fn f(ui: &mut Ui) { ui.horizontal(|ui| ui.vertical(|ui| { if x() { y(); } })); }",
            2,
        ),
        (
            "fn f(ui: &mut Ui) {
                ui.horizontal(|ui| { ui.vertical(|ui| { if x() { y(); } }); });
            }",
            3,
        ),
    ];
    for (src, expected) in cases {
        assert_eq!(complexity(&body_of(src)), expected, "{src}");
    }
}

#[test]
fn branches_in_macros_count_only_for_known_macros() {
    let cases = [
        (
            "fn f(a: bool) { println!(\"{}\", if a { 1 } else { 2 }); }",
            2,
        ),
        ("fn f(a: bool) { let v = vec![if a { 1 } else { 2 }]; }", 2),
        (
            "fn f(a: bool) { log::info!(\"{}\", match a { true => 1, false => 2 }); }",
            1,
        ),
        ("fn f(a: bool) { my_macro!(if a { 1 } else { 2 }); }", 0),
    ];
    for (src, expected) in cases {
        assert_eq!(complexity(&body_of(src)), expected, "{src}");
    }
}

#[test]
fn function_length_is_from_brace_to_brace() {
    let p = rv_syn::load_str(
        "/// Not counted.
fn outer(
    a: u32,
) -> u32 {
    // comment

    fn inner() {
        if x() {
            y();
        }
    }
    a
}
",
    );
    let maintainability = Maintainability::new(&p, &CallGraph::new(&p));
    let measures = |name: &str| {
        let found = maintainability
            .functions
            .iter()
            .find(|f| p.function(f.f).name == name);
        *found.expect("function")
    };
    // From the line of `{` to the line of `}`, blank lines, comments and
    // the nested function included; the signature above is not.
    assert_eq!(measures("outer").value(Measure::Lines), 10);
    assert_eq!(measures("inner").value(Measure::Lines), 5);
    // The nested function is measured on its own.
    assert_eq!(measures("outer").value(Measure::Complexity), 0);
    assert_eq!(measures("inner").value(Measure::Complexity), 1);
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

/// `i.viewport()` is a method of a dependency; the project has one method
/// of that name, in the module that calls `helper`.
const GUESSED_CYCLE: &str = "
mod a {
    pub struct A;
    impl A {
        pub fn viewport(&self) {}
        pub fn run(&self, ctx: &egui::Context) { crate::b::helper(ctx); }
    }
}
mod b {
    pub fn helper(ctx: &egui::Context) {
        ctx.input(|i| i.viewport());
    }
}
";

#[test]
fn a_call_guessed_from_the_method_name_makes_no_cycle() {
    let p = rv_syn::load_str(GUESSED_CYCLE);
    let calls = CallGraph::new(&p);
    assert_eq!(calls.edges.iter().filter(|e| e.guessed).count(), 1);
    let maintainability = Maintainability::new(&p, &calls);
    assert!(maintainability.cycles.is_empty());
    assert_eq!(maintainability.violations(), 0);
    assert_eq!(maintainability.score().modules, 100);

    // It is listed apart, with the guessed link only.
    assert_eq!(maintainability.possible_cycles.len(), 1);
    let possible = &maintainability.possible_cycles[0];
    assert_eq!(possible.modules.len(), 2);
    assert_eq!(possible.links.len(), 1);
    let text = maintainability_report(&p, &maintainability);
    for expected in [
        "None: no group of the 2 modules calls each other in a cycle.",
        "### Possible cycles (1)",
        "- `snippet::a`, `snippet::b`",
        "`snippet::b` → `snippet::a`: 1 guessed call, e.g. snippet.rs:11 in `helper`",
    ] {
        assert!(text.contains(expected), "missing `{expected}` in:\n{text}");
    }
}

#[test]
fn a_cycle_through_known_calls_is_not_listed_as_possible_too() {
    // The guessed call b -> a comes on top of the real one.
    let src = GUESSED_CYCLE.replace(
        "ctx.input(|i| i.viewport());",
        "ctx.input(|i| i.viewport()); crate::a::A.viewport();",
    );
    let p = rv_syn::load_str(&src);
    let maintainability = Maintainability::new(&p, &CallGraph::new(&p));
    assert_eq!(maintainability.cycles.len(), 1);
    assert!(maintainability.possible_cycles.is_empty());
    assert!(!maintainability_report(&p, &maintainability).contains("Possible cycles"));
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

/// Eight parameters (target 5, limit 7) in a short function.
const MANY: &str = "a: u8, b: u8, c: u8, d: u8, e: u8, f: u8, g: u8, h: u8";

fn measures_of(p: &rv_ir::Project) -> Maintainability {
    Maintainability::new(p, &CallGraph::new(p))
}

#[test]
fn an_allowed_clippy_lint_accepts_its_measure() {
    let p = rv_syn::load_str(&format!(
        "#[allow(clippy::too_many_arguments)]
         fn fixed({MANY}) {{}}
         #[expect(clippy::too_many_arguments, reason = \"given by the interface\")]
         fn expected({MANY}) {{}}
         #[allow(dead_code, clippy::too_many_lines)]
         fn other_lint({MANY}) {{}}
         struct S;
         #[allow(clippy::too_many_arguments)]
         impl S {{ fn method(&self, {MANY}) {{}} }}"
    ));
    let m = measures_of(&p);
    let level = |name: &str| {
        let f = m
            .functions
            .iter()
            .find(|f| p.function(f.f).name == name)
            .unwrap();
        (m.fn_level(f), f.level_counting_accepted(&m.limits))
    };
    assert_eq!(level("fixed"), (Level::Ok, Level::OverLimit));
    assert_eq!(level("expected"), (Level::Ok, Level::OverLimit));
    assert_eq!(level("method"), (Level::Ok, Level::OverLimit));
    // Allowing another lint accepts nothing about the parameters.
    assert_eq!(level("other_lint"), (Level::OverLimit, Level::OverLimit));
    assert_eq!(m.violations(), 1);
    assert_eq!(m.accepted().len(), 3);
    assert!(m.score().total > m.score_counting_accepted().total);

    let text = maintainability_report(&p, &m);
    assert!(text.contains("### Accepted (3)"), "{text}");
    assert!(text.contains("`clippy::too_many_arguments`"), "{text}");
    assert!(text.contains("counting them, the score is"), "{text}");
}

#[test]
fn accept_entries_match_the_end_of_the_path() {
    let mut p = rv_syn::load_str(&format!(
        "mod grid {{ pub fn step({MANY}) {{}} pub fn flux({MANY}) {{}} }}
         mod io {{ pub fn step({MANY}) {{}} }}"
    ));
    p.maintainability = rv_syn::maintainability_config_str(
        "[package.metadata.rustview.maintainability]
         accept = [\"grid::step: parameters\", \"io::*: parameters, lines\", \"nowhere: lines\", \"grid::flux: colour\"]",
    );
    let m = measures_of(&p);
    let accepted: Vec<&str> = m
        .accepted()
        .iter()
        .map(|f| p.function(f.f).qual_path.as_str())
        .collect();
    assert_eq!(accepted.len(), 2, "{accepted:?}");
    assert!(
        accepted
            .iter()
            .all(|a| a.ends_with("grid::step") || a.ends_with("io::step"))
    );
    // `grid::flux` stays a finding: its entry names an unknown measure.
    assert_eq!(m.violations(), 1);
    let text = maintainability_report(&p, &m);
    assert!(text.contains("accept `grid::step: parameters`"), "{text}");
    assert!(text.contains("## Configuration"), "{text}");
    assert!(text.contains("unknown measure `colour`"), "{text}");
    assert!(
        text.contains("accept `nowhere: lines` names no function"),
        "{text}"
    );
}

#[test]
fn limits_from_the_configuration() {
    let mut p = rv_syn::load_str("fn f(a: u8, b: u8, c: u8) {}");
    p.maintainability = rv_syn::maintainability_config_str(
        "[workspace.metadata.rustview.maintainability]
         limits = { parameters = { target = 1, limit = 2 }, file_lines = { target = 1, limit = 1 } }
         [package.metadata.rustview.maintainability.limits]
         parameters = { target = 2, limit = 4 }
         colour = { target = 1, limit = 2 }
         nesting = { target = 5, limit = 1 }",
    );
    let m = measures_of(&p);
    // The package wins over the workspace; broken entries are reported.
    assert_eq!(m.limits.params, Limit { target: 2, max: 4 });
    assert_eq!(m.limits.file_lines, Limit { target: 1, max: 1 });
    assert_eq!(m.limits.nesting, Limits::default().nesting);
    assert_eq!(m.fn_level(&m.functions[0]), Level::OverTarget);
    assert_eq!(m.config.problems.len(), 2, "{:?}", m.config.problems);
}

#[test]
fn json_has_every_function_with_its_measures() {
    let p = rv_syn::load_str(&format!(
        "fn small() {{}}
         #[allow(clippy::too_many_arguments)]
         fn fixed({MANY}) {{ if a > 0 {{ }} }}"
    ));
    let m = measures_of(&p);
    let v: serde_json::Value =
        serde_json::from_str(&rv_analysis::maintainability_json(&p, &m)).unwrap();
    assert_eq!(v["format"], 1);
    assert_eq!(v["limits"]["parameters"]["limit"], 7);
    let fns = v["functions"].as_array().unwrap();
    assert_eq!(fns.len(), 2);
    let fixed = fns
        .iter()
        .find(|f| f["path"].as_str().unwrap().ends_with("fixed"))
        .unwrap();
    assert_eq!(fixed["parameters"], 8);
    assert_eq!(fixed["complexity"], 1);
    assert_eq!(fixed["level"], "ok");
    assert_eq!(fixed["level_counting_accepted"], "over_limit");
    assert_eq!(fixed["accepted_by_lint"][0], "parameters");
    let exact = v["score"]["exact"]["total"].as_f64().unwrap();
    assert_eq!(v["score"]["total"], m.score().total);
    assert!((exact - m.exact_score(false).total).abs() < 1e-9);
    assert!(
        v["score_counting_accepted"]["exact"]["total"]
            .as_f64()
            .unwrap()
            < exact
    );
}
