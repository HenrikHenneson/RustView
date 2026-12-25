//! The whole window without a screen: every view, tab and command.

use std::path::Path;
use std::time::{Duration, Instant};

use eframe::App as _;
use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect, pos2, vec2};

use super::commands::{COMMANDS, RIBBON};
use super::*;
use crate::{EditorCommand, Options};

struct Window {
    ctx: egui::Context,
    app: App,
    time: f64,
}

impl Window {
    /// RustView's own GUI crate, loaded and analyzed.
    fn open(select: Option<&str>) -> Self {
        let ctx = egui::Context::default();
        let cc = eframe::CreationContext::_new_kittest(ctx.clone());
        let options = Options {
            path: Some(Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()),
            editor: EditorCommand::parse(crate::DEFAULT_EDITOR).expect("valid"),
            select: select.map(str::to_string),
            threads: None,
            callgraph: None,
            expressions: false,
            tab: None,
            dark: None,
            screenshot: None,
        };
        let app = App::new(&cc, options);
        let mut window = Window {
            ctx,
            app,
            time: 0.0,
        };
        window.wait(|app| app.analysis.is_some());
        window
    }

    fn wait(&mut self, until: impl Fn(&App) -> bool) {
        let started = Instant::now();
        while !until(&self.app) {
            assert!(
                started.elapsed() < Duration::from_secs(60),
                "never happened"
            );
            self.frame(vec![]);
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.time += 0.05;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 1000.0))),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let mut frame = eframe::Frame::_new_kittest();
        let app = &mut self.app;
        let mut output = self.ctx.run_ui(input, |ui| app.ui(ui, &mut frame));
        // No renderer takes them.
        output.textures_delta.clear();
    }

    fn press(&mut self, key: egui::Key, modifiers: Modifiers) {
        for pressed in [true, false] {
            self.frame(vec![Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            }]);
        }
    }

    fn click(&mut self, pos: Pos2) {
        self.frame(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            self.frame(vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
        self.frame(vec![]);
    }
}

#[test]
fn every_command_runs_in_every_view() {
    let mut w = Window::open(Some("DiagramView::ui"));
    assert!(w.app.selected.is_some());
    let views = COMMANDS.iter().filter(|c| c.id.starts_with("view."));
    for view in views {
        for c in COMMANDS {
            // These open dialogs or other programs.
            let leaves = ["project.open", "project.file", "function.editor"];
            if leaves.contains(&c.id) || c.id == "canvas.export" || c.id == "text.save" {
                continue;
            }
            // Reloading once is enough.
            if c.id == "project.reload" && view.id != "view.map" {
                continue;
            }
            w.app.run_command(view.id);
            if w.app.command_state(c.id).disabled.is_none() {
                w.app.run_command(c.id);
            }
            w.frame(vec![]);
        }
    }
}

#[test]
fn ribbon_and_view_follow_each_other() {
    let mut w = Window::open(None);
    for tab in &RIBBON[1..] {
        views::select_ribbon_tab(&w.ctx, tab.id);
        w.frame(vec![]);
        w.frame(vec![]);
        assert_eq!(w.app.center.ribbon(), tab.id);
    }
    // From the reports to the map: the ribbon comes along.
    w.press(egui::Key::Num4, Modifiers::COMMAND);
    w.frame(vec![]);
    assert!(w.app.center == CenterTab::Map);
    assert_eq!(w.app.ribbon_tab, "map");
}

#[test]
fn a_click_on_the_map_shows_the_file_and_the_start_page_can_be_left() {
    let mut w = Window::open(None);
    w.app.run_command("view.map");
    w.frame(vec![]);
    assert!(w.app.code.file.is_none());
    w.click(pos2(800.0, 500.0));
    assert!(w.app.code.file.is_some());

    w.app.run_command("project.start");
    w.frame(vec![]);
    assert!(w.app.shows_welcome());
    w.app.run_command("view.threads");
    assert!(!w.app.shows_welcome());
}

#[test]
fn typing_in_the_search_field_runs_no_command() {
    let mut w = Window::open(Some("DiagramView::ui"));
    w.app.run_command("function.find");
    w.frame(vec![]);
    let project = w.app.project.clone().expect("loaded");
    let f = w.app.selected.expect("selected");
    let expressions = w.app.diagram.shows_expressions(&project, f);
    w.press(egui::Key::E, Modifiers::NONE);
    assert_eq!(w.app.diagram.shows_expressions(&project, f), expressions);
}

#[test]
fn a_report_can_be_copied_before_it_was_shown() {
    let mut w = Window::open(None);
    assert!(w.app.command_state("text.copy").is_enabled());
    w.app.run_command("text.copy");
    let mut copied = String::new();
    w.ctx.output(|o| {
        for c in &o.commands {
            if let egui::OutputCommand::CopyText(text) = c {
                copied.clone_from(text);
            }
        }
    });
    assert!(copied.starts_with("# "), "{copied:?}");
    // While the analysis of a new version runs there is no text for it.
    w.app.analysis = None;
    assert!(!w.app.command_state("text.copy").is_enabled());
}

#[test]
fn a_project_that_failed_to_load_can_be_reloaded() {
    let dir = std::env::temp_dir().join(format!("rv-gui-broken-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("src/lib.rs"), "fn a() {}").unwrap();
    std::fs::write(dir.join("Cargo.toml"), "[package").unwrap();
    let mut w = Window::open(None);
    w.app.open_project(dir.clone());
    w.wait(|app| app.load_error.is_some());

    let manifest = "[package]\nname = \"mended\"\nversion = \"0.1.0\"\n[workspace]\n";
    std::fs::write(dir.join("Cargo.toml"), manifest).unwrap();
    w.press(egui::Key::F5, Modifiers::NONE);
    w.wait(|app| app.analysis.is_some());
    assert!(w.app.load_error.is_none());
    std::fs::remove_dir_all(dir).unwrap();
}
