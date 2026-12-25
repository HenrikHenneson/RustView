//! The tree of the sidebar: packages, targets, modules and functions.

use std::collections::{BTreeMap, HashMap};

use egui::Ui;
use rv_analysis::Maintainability;
use rv_analysis::maintainability::Level;
use rv_ir::{FileId, FnId, FnOwner, ModuleId, Package, Project, TestSummary};
use werkbank::{Icon, Node, Tree};

use crate::icons;

/// Functions with at least this many lines get their size shown.
const SHOW_SIZE_FROM: u32 = 50;
const MAX_SEARCH_HITS: usize = 500;
const SEARCH_ID: &str = "function_search";

pub enum TreeAction {
    None,
    Select(FnId),
    /// Double click: jump to the function in the external editor.
    Open(FnId),
    OpenFile(FileId),
}

/// What a row stands for. Folders are named by their path, so that they stay
/// open when the project is reloaded.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Key {
    Folder(String),
    Module(String, FileId),
    Fn(FnId),
    File(FileId),
    Note(String),
}

#[derive(Default)]
pub struct TreeView {
    filter: String,
    /// The rows and what they were made for.
    rows: Option<(Version, Vec<Node<Key>>)>,
}

#[derive(PartialEq)]
struct Version {
    generation: u64,
    /// The measures are there.
    measured: bool,
    filter: String,
}

impl TreeView {
    /// Puts the cursor into the search field.
    pub fn focus_search(&self, ctx: &egui::Context) {
        ctx.memory_mut(|m| m.request_focus(egui::Id::unique(SEARCH_ID)));
    }

    pub fn ui(
        &mut self,
        ui: &mut Ui,
        project: &Project,
        measures: Option<&Maintainability>,
        generation: u64,
        selected: Option<FnId>,
    ) -> TreeAction {
        ui.add_space(4.0);
        ui.add(
            egui::TextEdit::singleline(&mut self.filter)
                .id(egui::Id::unique(SEARCH_ID))
                .hint_text("Search functions…")
                .desired_width(f32::INFINITY),
        );
        ui.add_space(2.0);
        let version = Version {
            generation,
            measured: measures.is_some(),
            filter: self.filter.trim().to_lowercase(),
        };
        if self.rows.as_ref().is_none_or(|(v, _)| *v != version) {
            let rows = Rows::new(project, measures);
            let nodes = if version.filter.is_empty() {
                project.packages.iter().map(|p| rows.package(p)).collect()
            } else {
                rows.matches(&version.filter)
            };
            self.rows = Some((version, nodes));
        }
        let nodes = &self.rows.as_ref().expect("made above").1;
        let selected: Vec<Key> = selected.map(Key::Fn).into_iter().collect();
        let response = egui::ScrollArea::vertical()
            .id_salt("tree_scroll")
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let warning = ui.visuals().warn_fg_color;
                Tree::new("project_tree", nodes, &selected)
                    .warning_colour(warning)
                    .show(ui, |_, _| {})
            })
            .inner;
        match (response.double_clicked, response.clicked) {
            (Some(Key::Fn(f)), _) => TreeAction::Open(f),
            (_, Some(Key::Fn(f))) => TreeAction::Select(f),
            (_, Some(Key::Module(_, file) | Key::File(file))) => TreeAction::OpenFile(file),
            _ => TreeAction::None,
        }
    }
}

/// Builds the rows of a project.
struct Rows<'p> {
    project: &'p Project,
    /// Functions over a limit.
    over_limit: HashMap<FnId, bool>,
    /// Functions declared inside another one.
    nested: HashMap<FnId, Vec<FnId>>,
}

impl<'p> Rows<'p> {
    fn new(project: &'p Project, measures: Option<&Maintainability>) -> Self {
        let mut nested: HashMap<FnId, Vec<FnId>> = HashMap::new();
        for (i, f) in project.functions.iter().enumerate() {
            if let FnOwner::Nested { parent } = f.owner {
                nested.entry(parent).or_default().push(FnId(i as u32));
            }
        }
        let over_limit = measures
            .into_iter()
            .flat_map(|m| m.functions.iter().map(move |f| (m, f)))
            .map(|(m, f)| (f.f, m.fn_level(f) == Level::OverLimit))
            .collect();
        Rows {
            project,
            over_limit,
            nested,
        }
    }

    fn package(&self, package: &Package) -> Node<Key> {
        let name = &package.name;
        let mut children = Vec::new();
        if !package.in_workspace {
            children.push(note(name, "not a member of the workspace".into()));
        }
        for target in &package.targets {
            let title = format!("{} {}", target.kind.label(), target.name);
            let path = format!("{name}/{title}");
            children.push(match target.root_module {
                Some(root) => {
                    let file = self.project.module(root).file;
                    Node::new(Key::Module(path.clone(), file), title, Icon::Library)
                        .children(self.module(root, &path))
                }
                None => note(&path, format!("{title}: could not load")).warning(true),
            });
        }
        children.extend(self.unlinked(package));
        if !package.tests.is_empty() {
            children.push(note(name, tests_label(&package.tests)));
        }
        // With a single target its modules are what one wants to see.
        if let [target] = &mut children[..] {
            target.open = true;
        }
        let few = self.project.packages.len() <= 3;
        let node = Node::new(Key::Folder(name.clone()), name, Icon::Body).children(children);
        if few { node.open() } else { node }
    }

    /// The files of a package that no `mod` declaration reaches, to open them.
    fn unlinked(&self, package: &Package) -> Option<Node<Key>> {
        if package.unlinked_files.is_empty() {
            return None;
        }
        let files = package.unlinked_files.iter().map(|&f| {
            let path = &self.project.file(f).path;
            let shown = path.strip_prefix(&package.root_dir).unwrap_or(path);
            Node::new(Key::File(f), shown.display().to_string(), Icon::New)
        });
        let key = Key::Folder(format!("{}/unlinked", package.name));
        let node = Node::new(key, "not in any module tree", Icon::Folder);
        let count = package.unlinked_files.len().to_string();
        Some(node.detail(count).children(files.collect()))
    }

    /// The contents of a module: modules, free functions, then one group
    /// per impl or trait block.
    fn module(&self, m: ModuleId, path: &str) -> Vec<Node<Key>> {
        let module = self.project.module(m);
        let mut nodes: Vec<Node<Key>> = module
            .children
            .iter()
            .map(|&child| {
                let c = self.project.module(child);
                let path = format!("{path}/{}", c.name);
                let broken = self.project.file(c.file).parse_error.is_some();
                let children = self.module(child, &path);
                Node::new(Key::Module(path, c.file), &c.name, Icon::Folder)
                    .warning(broken)
                    .children(children)
            })
            .collect();
        let mut groups: BTreeMap<String, Vec<Node<Key>>> = BTreeMap::new();
        for &f in &module.functions {
            let func = self.project.function(f);
            match func.owner.group_label() {
                None if matches!(func.owner, FnOwner::Nested { .. }) => {}
                None => nodes.push(self.function(f)),
                Some(label) => groups.entry(label).or_default().push(self.function(f)),
            }
        }
        nodes.extend(groups.into_iter().map(|(label, functions)| {
            let key = Key::Folder(format!("{path}/{label}"));
            Node::new(key, label, Icon::Outline).children(functions)
        }));
        nodes
    }

    fn function(&self, f: FnId) -> Node<Key> {
        let func = self.project.function(f);
        let inside = self.nested.get(&f).into_iter().flatten();
        self.row(f, qualified(&func.sig, &func.name))
            .children(inside.map(|&n| self.function(n)).collect())
    }

    /// A function without what is declared in it.
    fn row(&self, f: FnId, label: String) -> Node<Key> {
        let lines = self.project.function(f).span.line_count();
        let over = self.over_limit.get(&f).copied().unwrap_or(false);
        let node = Node::new(Key::Fn(f), label, Icon::Custom(icons::function)).warning(over);
        if lines >= SHOW_SIZE_FROM {
            node.detail(format!("{lines} lines"))
        } else {
            node
        }
    }

    /// All functions with `needle` in their path, without folders.
    fn matches(&self, needle: &str) -> Vec<Node<Key>> {
        let all = self.project.functions.iter().enumerate();
        let mut hits: Vec<Node<Key>> = all
            .filter(|(_, f)| f.qual_path.to_lowercase().contains(needle))
            .map(|(i, f)| self.row(FnId(i as u32), f.qual_path.clone()))
            .collect();
        let found = hits.len();
        hits.truncate(MAX_SEARCH_HITS);
        if found == 0 {
            hits.push(note("search", "no matches".into()));
        } else if found > MAX_SEARCH_HITS {
            hits.push(note(
                "search",
                format!("… {} more", found - MAX_SEARCH_HITS),
            ));
        }
        hits
    }
}

/// A row that only says something; `at` tells equal texts apart.
fn note(at: &str, text: String) -> Node<Key> {
    Node::new(Key::Note(format!("{at}/{text}")), text, Icon::Info)
}

fn qualified(sig: &rv_ir::Signature, name: &str) -> String {
    let mut s = String::new();
    for (on, word) in [
        (sig.is_const, "const "),
        (sig.is_async, "async "),
        (sig.is_unsafe, "unsafe "),
    ] {
        if on {
            s.push_str(word);
        }
    }
    s + name
}

fn tests_label(t: &TestSummary) -> String {
    let parts: Vec<String> = [
        (t.test_fns, "tests"),
        (t.test_targets, "test targets"),
        (t.bench_targets, "benches"),
        (t.example_targets, "examples"),
    ]
    .iter()
    .filter(|(n, _)| *n > 0)
    .map(|(n, what)| format!("{n} {what}"))
    .collect();
    format!("{} (not shown)", parts.join(", "))
}
