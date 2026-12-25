//! Every command once: id, label, icon, shortcut. The ribbon, the keyboard
//! and the command search read this list, and all of them end in
//! [`App::run_command`]. What is clicked while drawing is collected and
//! executed at the end of the frame.

use std::path::PathBuf;

use egui::{Key, Modifiers, Ui};
use rv_layout::Orientation;
use werkbank::{Command, Group, Icon, Item, State, Tab};

use super::App;
use super::views::CenterTab;
use crate::diagram::DiagramCommand;
use crate::icons;
use crate::map_view::Shade;
use crate::threads::Mode;
use crate::view_command::ViewCommand;
use crate::wires::WireMode;

const CMD: Modifiers = Modifiers::COMMAND;
const PLAIN: Modifiers = Modifiers::NONE;

pub(super) static COMMANDS: &[Command] = &[
    Command::new("project.open", "Open project folder…", Icon::Open)
        .ribbon("Open project")
        .tip("A folder with a Cargo.toml: a package or a workspace.")
        .shortcut(CMD, Key::O),
    Command::new("project.file", "Open Rust file…", Icon::New)
        .ribbon("Open file")
        .tip("A single .rs file or a Cargo.toml."),
    Command::new("project.reload", "Reload", Icon::Import)
        .tip("Files are reloaded automatically when they change.")
        .shortcut(PLAIN, Key::F5),
    Command::new("project.start", "Start page", Icon::Library)
        .tip("Recent projects; the open one stays open."),
    Command::new("view.diagram", "Function diagram", Icon::Custom(icons::diagram))
        .ribbon("Diagram")
        .tip("The selected function as nested structures with data wires.")
        .shortcut(CMD, Key::Num1),
    Command::new("view.threads", "Threads", Icon::Custom(icons::threads))
        .tip("All threads and tasks of the project and how they communicate.")
        .shortcut(CMD, Key::Num2),
    Command::new("view.calls", "Call graph", Icon::Custom(icons::call_graph))
        .tip("Calls between modules, with drill-down to functions.")
        .shortcut(CMD, Key::Num3),
    Command::new("view.map", "Code map", Icon::Custom(icons::map))
        .tip("Every file as an area, colored by complexity, changes, duplicates or panics.")
        .shortcut(CMD, Key::Num4),
    Command::new("view.report", "Report", Icon::Report)
        .tip("Threads, communication, modules and hot spots as text, with links to the code.")
        .shortcut(CMD, Key::Num5),
    Command::new("view.maintainability", "Maintainability", Icon::Check)
        .ribbon("Quality score")
        .tip("Score and the functions, files and module cycles over their targets.")
        .shortcut(CMD, Key::Num6),
    Command::new("view.insights", "Insights", Icon::Chart)
        .tip("Hot spots from the git history, duplicates, panics, hub modules, tests.")
        .shortcut(CMD, Key::Num7),
    Command::new("function.find", "Find function", Icon::Search)
        .tip("Search all functions by a part of their path.")
        .shortcut(CMD, Key::F),
    Command::new("function.editor", "Open in editor", Icon::Export)
        .tip("The selected function in the external editor (--editor).")
        .shortcut(CMD, Key::E),
    Command::new("panel.side", "Sidebar", Icon::Custom(icons::left_panel))
        .tip("The tree of packages, modules and functions.")
        .shortcut(CMD, Key::B),
    Command::new("panel.details", "Details", Icon::Custom(icons::lower_panel))
        .tip("Measures, callers and callees of the selected function, below the tree.")
        .shortcut(CMD, Key::D),
    Command::new("panel.code", "Source code", Icon::Custom(icons::right_panel))
        .tip("The source at the right.")
        .shortcut(CMD, Key::K),
    Command::new("diagram.down", "Top-down", Icon::Custom(icons::down))
        .tip("Statements top to bottom, cases side by side."),
    Command::new("diagram.right", "Left-right", Icon::Custom(icons::right))
        .tip("Statements left to right, cases stacked."),
    Command::new("wires.auto", "Automatic", Icon::Check)
        .tip("All wires of small diagrams, in large ones those of the selected node."),
    Command::new("wires.all", "All", Icon::Layers)
        .tip("All data wires; those of the selected node stand out."),
    Command::new("wires.selected", "Selected", Icon::Probe)
        .tip("Only wires of the selected or hovered node."),
    Command::new("wires.off", "None", Icon::Outline).tip("No data wires."),
    Command::new("diagram.expressions", "Expressions", Icon::Custom(icons::function))
        .tip("Statements as data flow of their expressions, in the selected structure or the whole function.")
        .shortcut(PLAIN, Key::E),
    Command::new("diagram.expand", "Expand all", Icon::Layers),
    Command::new("diagram.collapse", "Collapse all", Icon::Rectangle),
    Command::new("diagram.auto", "Expand to fit", Icon::Fit)
        .tip("Expand from the outside in until enough is visible."),
    Command::new("canvas.fit", "Fit", Icon::Fit)
        .tip("Show the whole drawing.")
        .shortcut(PLAIN, Key::F),
    Command::new("canvas.in", "Zoom in", Icon::Custom(icons::zoom_in))
        .tip("Also Ctrl+wheel or pinching.")
        .shortcut(PLAIN, Key::Plus),
    Command::new("canvas.out", "Zoom out", Icon::Custom(icons::zoom_out))
        .shortcut(PLAIN, Key::Minus),
    Command::new("canvas.reset", "100 %", Icon::Zoom).shortcut(PLAIN, Key::Num0),
    Command::new("canvas.export", "Export picture…", Icon::Image)
        .ribbon("Export")
        .tip("Save the whole drawing as SVG or PNG."),
    Command::new("threads.graph", "Program graph", Icon::Custom(icons::threads))
        .ribbon("Graph")
        .tip("Threads from main on, with starts, channels and shared state."),
    Command::new("threads.communication", "Communication", Icon::Table)
        .ribbon("Matrix")
        .tip("Which thread talks to which: channels, shared state, joins."),
    Command::new("threads.functions", "By function", Icon::Custom(icons::function))
        .tip("Every function that starts threads, with its lanes."),
    Command::new("calls.depth1", "Crate", Icon::Body).tip("One box for the crate."),
    Command::new("calls.depth2", "2 levels", Icon::Body).tip("Modules grouped to two path segments."),
    Command::new("calls.depth3", "3 levels", Icon::Body).tip("Modules grouped to three path segments."),
    Command::new("calls.depth4", "All modules", Icon::Layers).tip("Every module on its own."),
    Command::new("calls.back", "Back to graph", Icon::Custom(icons::call_graph))
        .tip("From the functions of a module back to all modules."),
    Command::new("map.heat", "Hot spots", Icon::Custom(icons::heat))
        .tip("Complexity times commits: hard to change and changed often."),
    Command::new("map.complexity", "Complexity", Icon::Mesh)
        .tip("Sum of the complexity of the file's functions."),
    Command::new("map.commits", "Changes", Icon::Clock)
        .tip("Commits that changed the file in the year before the latest one."),
    Command::new("map.duplicates", "Duplicates", Icon::Duplicate)
        .tip("Share of the lines that also exist elsewhere."),
    Command::new("map.panics", "Panics", Icon::Power)
        .tip("Places with unwrap, expect, panic! or todo!."),
    Command::new("text.copy", "Copy text", Icon::Duplicate)
        .tip("The Markdown text, e.g. for a chat with an AI assistant."),
    Command::new("text.save", "Save text…", Icon::Save).tip("Save the text as Markdown."),
    Command::new("app.problems", "Problems", Icon::Info)
        .tip("Errors and warnings found while loading."),
    Command::new("app.theme", "Light / dark", Icon::Theme),
];

const CANVAS: Group = Group {
    label: "Viewport",
    items: &[
        Item::Large("canvas.fit"),
        Item::Stack(&["canvas.in", "canvas.out", "canvas.reset"]),
        Item::Large("canvas.export"),
    ],
};
const TEXTS: &[Item] = &[
    Item::Large("view.report"),
    Item::Large("view.maintainability"),
    Item::Large("view.insights"),
];

/// Every tab but the first belongs to a view and opens it.
pub(super) static RIBBON: &[Tab] = &[
    Tab {
        id: "home",
        label: "Home",
        groups: &[
            Group {
                label: "Project",
                items: &[
                    Item::Large("project.open"),
                    Item::Stack(&["project.file", "project.reload", "project.start"]),
                ],
            },
            Group {
                label: "Views",
                items: &[
                    Item::Large("view.diagram"),
                    Item::Large("view.threads"),
                    Item::Large("view.calls"),
                    Item::Large("view.map"),
                ],
            },
            Group {
                label: "Reports",
                items: TEXTS,
            },
            Group {
                label: "Function",
                items: &[Item::Large("function.find"), Item::Large("function.editor")],
            },
            Group {
                label: "Window",
                items: &[
                    Item::Stack(&["panel.side", "panel.details", "panel.code"]),
                    Item::Stack(&["app.problems"]),
                ],
            },
        ],
    },
    Tab {
        id: "diagram",
        label: "Diagram",
        groups: &[
            Group {
                label: "Direction",
                items: &[Item::Large("diagram.down"), Item::Large("diagram.right")],
            },
            Group {
                label: "Data wires",
                items: &[
                    Item::Large("wires.auto"),
                    Item::Stack(&["wires.all", "wires.selected", "wires.off"]),
                ],
            },
            Group {
                label: "Detail",
                items: &[
                    Item::Large("diagram.expressions"),
                    Item::Stack(&["diagram.expand", "diagram.collapse", "diagram.auto"]),
                ],
            },
            CANVAS,
            Group {
                label: "Function",
                items: &[Item::Large("function.find"), Item::Large("function.editor")],
            },
        ],
    },
    Tab {
        id: "threads",
        label: "Threads",
        groups: &[
            Group {
                label: "Show",
                items: &[
                    Item::Large("threads.graph"),
                    Item::Large("threads.communication"),
                    Item::Large("threads.functions"),
                ],
            },
            CANVAS,
        ],
    },
    Tab {
        id: "calls",
        label: "Call graph",
        groups: &[
            Group {
                label: "Group modules",
                items: &[
                    Item::Stack(&["calls.depth1", "calls.depth2", "calls.depth3"]),
                    Item::Large("calls.depth4"),
                    Item::Large("calls.back"),
                ],
            },
            CANVAS,
        ],
    },
    Tab {
        id: "map",
        label: "Code map",
        groups: &[Group {
            label: "Color by",
            items: &[
                Item::Large("map.heat"),
                Item::Large("map.complexity"),
                Item::Large("map.commits"),
                Item::Large("map.duplicates"),
                Item::Large("map.panics"),
            ],
        }],
    },
    Tab {
        id: "texts",
        label: "Reports",
        groups: &[
            Group {
                label: "Show",
                items: TEXTS,
            },
            Group {
                label: "Text",
                items: &[Item::Large("text.copy"), Item::Large("text.save")],
            },
        ],
    },
];

/// Actions collected while drawing and executed at the end of the frame.
pub(super) enum Action {
    Run(&'static str),
    Open(PathBuf),
    ClearRecent,
}

fn view(id: &str) -> Option<CenterTab> {
    Some(match id {
        "view.diagram" => CenterTab::Diagram,
        "view.threads" => CenterTab::Threads,
        "view.calls" => CenterTab::CallGraph,
        "view.map" => CenterTab::Map,
        "view.report" => CenterTab::Report,
        "view.maintainability" => CenterTab::Maintainability,
        "view.insights" => CenterTab::Insights,
        _ => return None,
    })
}

fn wire_mode(id: &str) -> Option<WireMode> {
    Some(match id {
        "wires.auto" => WireMode::Auto,
        "wires.all" => WireMode::All,
        "wires.selected" => WireMode::Selected,
        "wires.off" => WireMode::Off,
        _ => return None,
    })
}

fn thread_mode(id: &str) -> Option<Mode> {
    Some(match id {
        "threads.graph" => Mode::Program,
        "threads.communication" => Mode::Communication,
        "threads.functions" => Mode::ByFunction,
        _ => return None,
    })
}

fn depth(id: &str) -> Option<usize> {
    id.strip_prefix("calls.depth")?.parse().ok()
}

fn shade(id: &str) -> Option<Shade> {
    Some(match id {
        "map.heat" => Shade::Heat,
        "map.complexity" => Shade::Complexity,
        "map.commits" => Shade::Commits,
        "map.duplicates" => Shade::Duplicates,
        "map.panics" => Shade::Panics,
        _ => return None,
    })
}

fn canvas_command(id: &str) -> Option<ViewCommand> {
    Some(match id {
        "canvas.fit" => ViewCommand::Fit,
        "canvas.in" => ViewCommand::ZoomIn,
        "canvas.out" => ViewCommand::ZoomOut,
        "canvas.reset" => ViewCommand::ZoomReset,
        "canvas.export" => ViewCommand::Export,
        _ => return None,
    })
}

fn diagram_command(id: &str) -> Option<DiagramCommand> {
    Some(match id {
        "diagram.expand" => DiagramCommand::ExpandAll,
        "diagram.collapse" => DiagramCommand::CollapseAll,
        "diagram.auto" => DiagramCommand::AutoExpand,
        "diagram.expressions" => DiagramCommand::Expressions,
        _ => return None,
    })
}

impl App {
    /// Whether a command can run now, why not, and whether it is switched on.
    pub(super) fn command_state(&self, id: &str) -> State {
        match id {
            "project.open" | "project.file" | "app.theme" => return State::enabled(),
            // Also after a failed load, to try again.
            "project.reload" => return self.reload_state(),
            _ => {}
        }
        let Some(project) = &self.project else {
            return State::disabled("No project is open.");
        };
        if let Some(on) = self.switched_on(id) {
            return State::active(on);
        }
        match id {
            "app.problems" if project.diagnostics.is_empty() => State::disabled("None were found."),
            "function.editor" if self.selected.is_none() => {
                State::disabled("No function is selected.")
            }
            "text.copy" | "text.save" if self.analysis.is_none() => {
                State::disabled("The analysis is still running.")
            }
            "calls.back" if !self.callgraph.is_focused() => {
                State::disabled("All modules are shown.")
            }
            _ if canvas_command(id).is_some() => self.canvas_state(),
            _ if diagram_command(id).is_some() && self.selected.is_none() => {
                State::disabled("No function is selected.")
            }
            "diagram.expressions" => State::active(
                self.selected
                    .is_some_and(|f| self.diagram.shows_expressions(project, f)),
            ),
            _ => State::enabled(),
        }
    }

    fn reload_state(&self) -> State {
        if self.loader.path().is_none() {
            State::disabled("No project is open.")
        } else if self.loader.is_busy() {
            State::disabled("Loading already.")
        } else {
            State::enabled()
        }
    }

    /// For commands that choose or switch something: whether it is on.
    fn switched_on(&self, id: &str) -> Option<bool> {
        let chosen = view(id)
            .map(|v| v == self.center && !self.show_start)
            .or_else(|| wire_mode(id).map(|m| m == self.diagram.wire_mode))
            .or_else(|| thread_mode(id).map(|m| m == self.threads.mode))
            .or_else(|| depth(id).map(|d| d == self.callgraph.depth()))
            .or_else(|| shade(id).map(|s| s == self.map.shade));
        chosen.or(match id {
            "diagram.down" => Some(self.diagram.orientation == Orientation::Vertical),
            "diagram.right" => Some(self.diagram.orientation == Orientation::Horizontal),
            "panel.side" => Some(self.panels.side),
            "panel.details" => Some(self.panels.details),
            "panel.code" => Some(self.panels.code),
            "project.start" => Some(self.show_start),
            _ => None,
        })
    }

    /// Zoom and export need a view with a drawing.
    fn canvas_state(&self) -> State {
        let has_drawing = match self.center {
            CenterTab::Diagram => self.selected.is_some(),
            CenterTab::Threads => self.threads.mode != Mode::ByFunction,
            CenterTab::CallGraph => !self.callgraph.is_focused(),
            _ => false,
        };
        if has_drawing && !self.show_start {
            State::enabled()
        } else {
            State::disabled("There is no drawing in the viewport.")
        }
    }

    pub(super) fn run_command(&mut self, id: &'static str) {
        if let Some(view) = view(id) {
            self.show_view(view);
        } else if let Some(mode) = wire_mode(id) {
            self.diagram.wire_mode = mode;
        } else if let Some(mode) = thread_mode(id) {
            self.threads.mode = mode;
        } else if let Some(depth) = depth(id) {
            self.callgraph.set_depth(depth);
        } else if let Some(shade) = shade(id) {
            self.map.shade = shade;
        } else if let Some(command) = canvas_command(id) {
            self.run_canvas_command(command);
        } else if let Some(command) = diagram_command(id) {
            self.run_diagram_command(command);
        } else {
            self.run_app_command(id);
        }
    }

    fn run_canvas_command(&mut self, command: ViewCommand) {
        match self.center {
            CenterTab::Diagram => self.run_diagram_command(DiagramCommand::View(command)),
            CenterTab::Threads => self.threads.command(command),
            CenterTab::CallGraph => self.callgraph.command(command),
            _ => {}
        }
    }

    fn run_diagram_command(&mut self, command: DiagramCommand) {
        if let (Some(project), Some(f)) = (&self.project, self.selected) {
            self.diagram.command(project, f, command);
        }
    }

    fn run_app_command(&mut self, id: &str) {
        let toggle = |on: &mut bool| *on = !*on;
        match id {
            "project.open" => self.pick_folder(),
            "project.file" => self.pick_file(),
            "project.reload" => self.loader.reload(),
            "project.start" => toggle(&mut self.show_start),
            "function.find" => {
                self.panels.side = true;
                self.tree.focus_search(&self.ctx);
            }
            "function.editor" => {
                if let Some(f) = self.selected {
                    self.open_fn_in_editor(f);
                }
            }
            "panel.side" => toggle(&mut self.panels.side),
            "panel.details" => {
                toggle(&mut self.panels.details);
                self.panels.side |= self.panels.details;
            }
            "panel.code" => toggle(&mut self.panels.code),
            "diagram.down" => self.diagram.orientation = Orientation::Vertical,
            "diagram.right" => self.diagram.orientation = Orientation::Horizontal,
            "calls.back" => self.callgraph.show_all_modules(),
            "text.copy" | "text.save" => self.run_text_command(id),
            "app.problems" => toggle(&mut self.show_diagnostics),
            "app.theme" => {
                let dark = self.ctx.global_style().visuals.dark_mode;
                self.ctx.set_theme(if dark {
                    egui::Theme::Light
                } else {
                    egui::Theme::Dark
                });
            }
            _ => debug_assert!(false, "command {id} does nothing"),
        }
    }

    fn run_text_command(&mut self, id: &str) {
        let Some((project, analysis)) = self.project.clone().zip(self.analysis.take()) else {
            return;
        };
        let (ctx, generation) = (self.ctx.clone(), self.generation);
        let view = self.text_view(self.text_tab);
        view.update(&project, &analysis, generation);
        let message = match id {
            "text.copy" => Some(view.copy(&ctx)),
            _ => view.save(&project),
        };
        self.analysis = Some(analysis);
        if let Some(message) = message {
            self.show_message(message);
        }
    }

    /// Files dropped onto the window.
    pub(super) fn dropped_files(&mut self, ui: &Ui) {
        let dropped = ui.input(|i| {
            i.raw.dropped_files.iter().find_map(|f| {
                let path = f.path();
                (!path.as_os_str().is_empty()).then(|| path.to_path_buf())
            })
        });
        if let Some(path) = dropped {
            self.actions.push(Action::Open(path));
        }
    }

    pub(super) fn run_actions(&mut self) {
        for action in std::mem::take(&mut self.actions) {
            match action {
                Action::Run(id) => self.run_command(id),
                Action::Open(path) => self.open_project(path),
                Action::ClearRecent => self.recent.clear(),
            }
        }
    }

    fn pick_folder(&mut self) {
        let title = "Open Rust project folder";
        if let Some(dir) = self.dialog().set_title(title).pick_folder() {
            self.open_project(dir);
        }
    }

    fn pick_file(&mut self) {
        let picked = self
            .dialog()
            .set_title("Open Rust file")
            .add_filter("Rust source or Cargo.toml", &["rs", "toml"])
            .pick_file();
        if let Some(file) = picked {
            self.open_project(file);
        }
    }

    /// File dialog starting next to the current or last project.
    fn dialog(&self) -> rfd::FileDialog {
        let start = self
            .loader
            .path()
            .or(self.recent.first().map(PathBuf::as_path))
            .and_then(|p| p.parent());
        match start {
            Some(dir) => rfd::FileDialog::new().set_directory(dir),
            None => rfd::FileDialog::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn the_ribbon_names_only_commands_that_exist_and_all_of_them() {
        let known: HashSet<&str> = COMMANDS.iter().map(|c| c.id).collect();
        assert_eq!(known.len(), COMMANDS.len(), "an id is used twice");
        let mut shown: HashSet<&str> = RIBBON
            .iter()
            .flat_map(|t| t.groups)
            .flat_map(|g| g.commands())
            .collect();
        // At the right end on every tab.
        shown.insert("app.theme");
        assert_eq!(shown, known);
    }

    #[test]
    fn no_shortcut_is_used_twice() {
        let mut seen = HashSet::new();
        for c in COMMANDS {
            if let Some(s) = c.shortcut {
                assert!(seen.insert(format!("{s:?}")), "{} repeats {s:?}", c.id);
            }
        }
    }
}
