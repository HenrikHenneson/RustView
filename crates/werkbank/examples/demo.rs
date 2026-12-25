//! The smallest application with a ribbon, a tree and a settings page.
//!
//! `cargo run -p werkbank --example demo`
//!
//! Meant to be copied: the three things an application provides are all
//! here — the command list, a state per command, and one `run` that does
//! what was asked.

use eframe::egui;
use egui::{Key, Modifiers};
use werkbank::{Command, Group, Host, Icon, Item, Node, Ribbon, State, Tab, Tree};

static COMMANDS: &[Command] = &[
    Command::new("add", "Add part", Icon::Rectangle)
        .ribbon("Add")
        .shortcut(Modifiers::COMMAND, Key::N),
    Command::new("delete", "Delete", Icon::Delete)
        .tip("Remove the selected part")
        .shortcut(Modifiers::NONE, Key::Delete),
    Command::new("grid", "Show grid", Icon::Mesh),
    Command::new("theme", "Light / dark", Icon::Theme),
];

static RIBBON: &[Tab] = &[
    Tab {
        id: "model",
        label: "Model",
        groups: &[Group {
            label: "Parts",
            items: &[Item::Large("add"), Item::Large("delete")],
        }],
    },
    Tab {
        id: "view",
        label: "View",
        groups: &[Group {
            label: "Display",
            items: &[Item::Stack(&["grid", "theme"])],
        }],
    },
];

#[derive(Default)]
struct Demo {
    parts: Vec<String>,
    selected: Option<usize>,
    grid: bool,
    light: bool,
}

impl Demo {
    fn state(&self, id: &str) -> State {
        match id {
            "delete" if self.selected.is_none() => State::disabled("Select a part first"),
            "grid" => State::active(self.grid),
            "theme" => State::active(self.light),
            _ => State::enabled(),
        }
    }

    fn run(&mut self, id: &str, ctx: &egui::Context) {
        match id {
            "add" => {
                self.parts.push(format!("Part {}", self.parts.len() + 1));
                self.selected = Some(self.parts.len() - 1);
            }
            "delete" => {
                if let Some(index) = self.selected.take() {
                    self.parts.remove(index);
                }
            }
            "grid" => self.grid = !self.grid,
            "theme" => {
                self.light = !self.light;
                ctx.set_theme(if self.light {
                    egui::Theme::Light
                } else {
                    egui::Theme::Dark
                });
            }
            _ => {}
        }
    }
}

impl eframe::App for Demo {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let mut run = None;
        let mut select = None;
        {
            let state = |id: &str| self.state(id);
            let text = |s: &'static str| s;
            let host = Host {
                commands: COMMANDS,
                state: &state,
                text: &text,
            };
            run = run.or(werkbank::shortcut_pressed(ui.ctx(), &host));
            egui::Panel::top("ribbon")
                .frame(egui::Frame::NONE)
                .show(ui, |ui| {
                    let response = Ribbon::new("ribbon", RIBBON).show(ui, &host, |ui| {
                        if let Some(id) = werkbank::Finder::new("find")
                            .hint("Find command")
                            .show(ui, &host)
                        {
                            run = Some(id);
                        }
                    });
                    run = run.or(response.clicked);
                });

            let nodes = vec![Node::new(None, "Model", Icon::Model).open().children(
                self.parts
                    .iter()
                    .enumerate()
                    .map(|(index, name)| Node::new(Some(index), name.clone(), Icon::Body))
                    .collect(),
            )];
            let selected = [self.selected];
            egui::Panel::left("tree")
                .default_size(220.0)
                .show(ui, |ui| {
                    let response = Tree::new("tree", &nodes, &selected).show(ui, |ui, _key| {
                        if werkbank::menu_item(ui, &host, "delete") {
                            run = Some("delete");
                        }
                    });
                    if let Some(key) = response.clicked {
                        select = Some(key);
                    }
                });
        }
        egui::CentralPanel::default().show(ui, |ui| {
            ui.label(match self.selected {
                Some(index) => format!("Selected: {}", self.parts[index]),
                None => "Nothing selected".into(),
            });
        });
        // Applied after drawing, like the commands: nothing changes the
        // state while the frame is still being drawn from it.
        if let Some(key) = select {
            self.selected = key;
        }
        let ctx = ui.ctx().clone();
        if let Some(id) = run {
            self.run(id, &ctx);
        }
    }
}

fn main() -> eframe::Result {
    eframe::run_native(
        "werkbank demo",
        eframe::NativeOptions::default(),
        Box::new(|_| Ok(Box::<Demo>::default())),
    )
}
