//! Insights: duplicates, panics and unsafe, coupling, history.

use rv_analysis::insights::{Insights, RiskKind};
use rv_analysis::maintainability::baseline::Baseline;
use rv_analysis::{
    CallGraph, Maintainability, insights_json, insights_report, maintainability_json,
};
use rv_ir::{Commit, FileChange, FileId, History, Project};

fn insights(project: &Project, history: Option<&History>) -> Insights {
    Insights::new(project, &CallGraph::new(project), history)
}

const COPY: &str = "
    let mut total = 0.0;
    for (i, row) in rows.iter().enumerate() {
        let weight = if i % 2 == 0 { 1.5 } else { 0.5 };
        for value in row.values() {
            total += weight * value.abs().max(1e-9);
        }
        if total > limit { return Err(Error::TooLarge(i, total)); }
    }
    let mean = total / rows.len() as f64;
    log.push(format!(\"mean {mean}\"));
";

#[test]
fn a_copy_is_found_despite_layout_comments_and_numbers() {
    let other = COPY
        .replace("1.5", "2.5")
        .replace("total += ", "// same\n total\n += ");
    let p = rv_syn::load_str(&format!(
        "fn a() {{ {COPY} first(mean) }}\nfn b() {{ let x = 1; {other} second(mean, x) }}\nfn c() {{ }}"
    ));
    let i = insights(&p, None);
    assert_eq!(i.duplicates.len(), 1);
    let names: Vec<&str> = i.duplicates[0]
        .places
        .iter()
        .map(|d| p.function(d.f).name.as_str())
        .collect();
    assert_eq!(names, ["a", "b"]);
    assert!(i.duplicated() >= 20, "{}", i.duplicated());
}

#[test]
fn renamed_code_and_tables_are_no_duplicates() {
    let other = COPY.replace("total", "sum").replace("weight", "w");
    let table: String = (0..60)
        .map(|i| format!("map.insert(\"k{i}\", {i});\n"))
        .collect();
    let p = rv_syn::load_str(&format!(
        "fn a() {{ {COPY} }}\nfn b() {{ {other} }}\nfn t() {{ {table} }}\nfn u() {{ {table} }}"
    ));
    assert_eq!(insights(&p, None).duplicates, []);
}

#[test]
fn panics_and_unsafe() {
    let p = rv_syn::load_str(
        r#"
fn f(p: &mut Parser, q: *const u8) {
    a.unwrap();
    m.lock().unwrap();
    r.expect("open");
    p.expect(Token::Comma);
    b.unwrap_or(1);
    if x != y { unreachable!() }
    // .unwrap() in a comment, and ".unwrap()" in a text
    let s = ".unwrap()";
    // SAFETY: q is valid for the whole call.
    let v =
        unsafe { *q };

    unsafe { free(q) };
}
#[cfg(test)]
mod tests { #[test] fn t() { x.unwrap(); } }
"#,
    );
    let i = insights(&p, None);
    let sites = &i.risks[0].sites;
    let expected = [
        (3, RiskKind::Unwrap),
        (5, RiskKind::Expect),
        (8, RiskKind::Panic),
        (13, RiskKind::Unsafe),
        (15, RiskKind::UnexplainedUnsafe),
    ];
    assert_eq!(sites, &expected);
    assert_eq!(i.risks.len(), 1);
    assert_eq!((i.files[0].panics, i.files[0].unsafe_blocks), (3, 2));
}

#[test]
fn a_hub_is_called_by_many_and_calls_many() {
    let p = rv_syn::load_str(
        "mod hub { pub fn h() { crate::x::f(); crate::y::f(); crate::z::f(); } }
         mod a { fn g() { crate::hub::h(); } } mod b { fn g() { crate::hub::h(); } }
         mod c { fn g() { crate::hub::h(); crate::x::f(); } }
         mod x { pub fn f() {} } mod y { pub fn f() {} } mod z { pub fn f() {} }",
    );
    let i = insights(&p, None);
    let hubs: Vec<String> = i.hubs().map(|m| p.module(m.module).name.clone()).collect();
    assert_eq!(hubs, ["hub"]);
    assert_eq!(i.modules[0].instability(), 0.5);
}

/// Two files without calls between them.
fn two_files() -> Project {
    let mut p = rv_syn::load_str("fn a(x: u32) { if x > 1 { b(); } }");
    let mut q = rv_syn::load_str("mod other { fn c() {} }");
    q.files[0].path = "other.rs".into();
    p.files.append(&mut q.files);
    let mut module = q.modules.remove(1);
    module.file = FileId(1);
    module.functions.clear();
    p.modules.push(module);
    p
}

#[test]
fn history_gives_hot_spots_and_change_coupling() {
    let p = two_files();
    let change = |file| FileChange {
        file: FileId(file),
        added: 2,
        deleted: 1,
    };
    let commit = |author: &str, files: Vec<FileChange>| Commit {
        time: 0,
        author: author.into(),
        files,
    };
    let mut commits = vec![commit("a", vec![change(0), change(1)]); 5];
    commits.push(commit("b", vec![change(0)]));
    let history = History {
        days: 365,
        commits,
        shallow: false,
    };
    let i = insights(&p, Some(&history));
    let hot = i.hot_spots().next().expect("hot spot");
    assert_eq!((hot.file, hot.heat()), (FileId(0), 6));
    assert_eq!((hot.churn.lines, hot.churn.authors), (18, 2));
    let c = i.co_changes[0];
    assert_eq!(
        (c.a, c.b, c.together, c.linked),
        (FileId(0), FileId(1), 5, false)
    );
    assert!((c.degree - 10.0 / 11.0).abs() < 1e-6);

    let text = insights_report(&p, &i);
    assert!(text.contains("neither calls or names"), "{text}");
    let json: serde_json::Value = serde_json::from_str(&insights_json(&p, &i)).expect("json");
    assert_eq!(json["history"]["commits"], 6);
    assert!(
        !json.to_string().contains("\"a\","),
        "authors are not named"
    );
}

#[test]
fn without_history_the_report_says_so() {
    let p = rv_syn::load_str("fn a() {}");
    let text = insights_report(&p, &insights(&p, None));
    assert!(text.contains("No git history found"));
}

#[test]
fn a_baseline_accepts_old_findings_but_not_worse_ones() {
    let nested = |depth: usize| {
        let (open, close) = ("if x { ".repeat(depth), "}".repeat(depth));
        format!("fn f(x: bool) {{ {open}g(); {close} }}")
    };
    let measure = |src: &str| {
        let p = rv_syn::load_str(src);
        let m = Maintainability::new(&p, &CallGraph::new(&p));
        (p, m)
    };
    let (p, m) = measure(&nested(9));
    let baseline = Baseline::parse(&maintainability_json(&p, &m)).expect("baseline");
    let same = baseline.compare(&p, &m);
    assert_eq!((same.regressions.len(), same.known), (0, 2));

    let (p, m) = measure(&nested(10));
    let worse = baseline.compare(&p, &m);
    assert_eq!(worse.regressions.len(), 2, "{:?}", worse.regressions);
    assert!(worse.regressions[0].contains("complexity 55 (was 45, limit 30)"));

    let (p, m) = measure(&format!(
        "{} {}",
        nested(9),
        nested(8).replace("fn f", "fn new")
    ));
    let added = baseline.compare(&p, &m);
    assert!(added.regressions.iter().all(|r| r.contains("new function")));
    assert!(Baseline::parse("{}").is_err());
}

/// What `after` has over a limit that `before` had not.
fn regressions(before: &str, after: &str) -> Vec<String> {
    let measure = |src: &str| {
        let p = rv_syn::load_str(src);
        let m = Maintainability::new(&p, &CallGraph::new(&p));
        (p, m)
    };
    let (p, m) = measure(before);
    let baseline = Baseline::parse(&maintainability_json(&p, &m)).expect("baseline");
    let (p, m) = measure(after);
    baseline.compare(&p, &m).regressions
}

#[test]
fn a_cycle_may_shrink_but_not_grow() {
    let large = "mod a { pub fn f() { crate::b::f(); } }
        mod b { pub fn f() { crate::c::f(); } pub fn k() { crate::a::f(); } }
        mod c { pub fn f() { crate::a::f(); } }";
    let small = large.replace(
        "mod c { pub fn f() { crate::a::f(); } }",
        "mod c { pub fn f() {} }",
    );
    assert_eq!(regressions(large, &small), Vec::<String>::new());
    let grown = regressions(&small, large);
    assert_eq!(grown.len(), 1, "{grown:?}");
}

#[test]
fn functions_of_the_same_path_are_not_mixed_up() {
    let from = |ty: &str, depth: usize| {
        let (open, close) = ("if x { ".repeat(depth), "}".repeat(depth));
        format!("impl From<{ty}> for T {{ fn from(x: {ty}) -> T {{ {open}g(); {close} T }} }}\n")
    };
    let old = from("u8", 9);
    let with_small = from("u16", 0) + &old;
    assert_eq!(regressions(&old, &with_small), Vec::<String>::new());
    // A second one over the limits is new, wherever it is.
    let with_large = from("u16", 8) + &old;
    assert_eq!(regressions(&old, &with_large).len(), 2);
}
