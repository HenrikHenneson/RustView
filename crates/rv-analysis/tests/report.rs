//! The Markdown project report and the call resolution it relies on.

use rv_analysis::CallGraph;

const SRC: &str = r#"
fn main() {
    let (tx, rx) = std::sync::mpsc::sync_channel::<Messung>(4);
    let stand = Arc::new(Mutex::new(0));
    let s = stand.clone();
    std::thread::Builder::new()
        .name("messen".into())
        .spawn(move || messen(tx, s))
        .unwrap();
    while let Ok(m) = rx.recv() {
        *stand.lock().unwrap() += 1;
    }
}

fn messen(tx: SyncSender<Messung>, stand: Arc<Mutex<u32>>) {
    loop {
        if *stand.lock().unwrap() > 3 {
            break;
        }
        tx.send(Messung).unwrap();
    }
}

struct Messung;
"#;

#[test]
fn report_lists_threads_channels_and_shared_state() {
    let p = rv_syn::load_str(SRC);
    let text = rv_analysis::report(&p);
    for expected in [
        "## Overview",
        "## Threads of `snippet::main`",
        "**#1 thread 'messen'** — started by #0 at snippet.rs:6 in `snippet::main`",
        "**`tx → rx`** #1 → #0",
        "message `Messung`, capacity 4",
        "send in #1 thread 'messen': `send` in `snippet::messen` (snippet.rs:20) — blocking",
        "recv in #0 main thread: `recv` in `snippet::main` (snippet.rs:10) — blocking",
        "**`stand`** `Mutex`: used by #0, #1",
        "## Hot spots",
        "- thread names: `\"messen\"`",
        "- channel ends: `tx`, `rx`",
        "## Limits of this report",
    ] {
        assert!(text.contains(expected), "missing {expected:?} in\n{text}");
    }
}

#[test]
fn common_std_method_names_are_not_guessed() {
    let p = rv_syn::load_str(
        r#"
        struct Puffer;
        impl Puffer {
            fn len(&self) -> usize { 0 }
            fn leeren(&mut self) {}
        }
        fn f(v: Vec<u8>, p: &mut Puffer) -> usize {
            p.leeren();
            v.len()
        }
        "#,
    );
    let graph = CallGraph::new(&p);
    let callees: Vec<&str> = graph
        .edges
        .iter()
        .map(|e| p.function(e.callee).name.as_str())
        .collect();
    assert_eq!(
        callees,
        ["leeren"],
        "`v.len()` must not resolve to `Puffer::len`"
    );
}

#[test]
fn calling_a_local_closure_is_not_a_call_to_a_function_of_that_name() {
    let p = rv_syn::load_str(
        "fn build() {}
         fn run(build: impl Fn()) { build(); }
         fn other() { let build = || (); build(); }
         fn real() { build(); }",
    );
    let calls = CallGraph::new(&p);
    let callers: Vec<&str> = calls
        .edges
        .iter()
        .map(|e| p.function(e.caller).name.as_str())
        .collect();
    assert_eq!(callers, ["real"]);
}

/// (caller, callee, guessed) of every call edge.
fn edges(p: &rv_ir::Project) -> Vec<(&str, &str, bool)> {
    CallGraph::new(p)
        .edges
        .iter()
        .map(|e| {
            let name = |f| p.function(f).qual_path.as_str();
            (name(e.caller), name(e.callee), e.guessed)
        })
        .collect()
}

#[test]
fn a_method_found_by_its_name_alone_is_marked_as_guessed() {
    let p = rv_syn::load_str(
        "struct Node;
         impl Node {
             fn open(self, open: bool) -> Self { self }
             fn show(&self) {}
             fn both(&self) { self.show(); }
         }
         fn typed(n: &Node) { n.show(); }
         fn chain() { Node::default().show(); }
         fn unknown(ctx: &egui::Context, flag: bool) {
             ctx.input(|i| i.show());
             egui::Window::new(\"x\").open(flag);
         }",
    );
    assert_eq!(
        edges(&p),
        [
            ("snippet::Node::both", "snippet::Node::show", false),
            ("snippet::typed", "snippet::Node::show", false),
            ("snippet::chain", "snippet::Node::show", false),
            ("snippet::unknown", "snippet::Node::show", true),
            ("snippet::unknown", "snippet::Node::open", true),
        ]
    );
}

#[test]
fn a_method_call_only_resolves_to_a_method_it_fits() {
    let p = rv_syn::load_str(
        "struct Pen;
         impl Pen {
             fn line(&mut self, from: Pos, to: Pos) {}
             fn fresh() -> Pen { Pen }
             fn width(&self) -> f32 { 1.0 }
             fn ui(&mut self, ui: &mut Ui) {}
         }
         struct Panel;
         impl Panel {
             fn ui(&mut self, ui: &mut Ui, frame: &mut Frame) {}
         }
         fn plot(plot: &mut PlotUi, pen: &mut Pen, a: Pos, b: Pos) {
             plot.line(series(a, b));
             pen.line(a, b);
             plot.fresh();
             plot.width(2.0);
             egui::MenuBar::new().ui(ui, |ui| ui.separator());
         }",
    );
    assert_eq!(
        edges(&p),
        [("snippet::plot", "snippet::Pen::line", false)],
        "one argument is not `Pen::line`, `fresh` has no `self`, `width` takes nothing; \
         the two arguments of `ui` do not pick `Panel::ui` out of two methods `ui`"
    );
}
