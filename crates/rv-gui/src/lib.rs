//! egui front end of RustView.

use std::path::PathBuf;

mod app;
mod callgraph_view;
mod canvas;
mod code_view;
mod comm_view;
mod details;
mod diagram;
mod editor;
mod export;
mod headless;
mod highlight;
mod icons;
mod loader;
mod lookup;
mod map_view;
mod program_view;
mod report_view;
mod screenshot;
mod style;
mod threads;
mod tree;
mod view_command;
mod widgets;
mod window_frame;
mod wires;

pub use editor::{DEFAULT_TEMPLATE as DEFAULT_EDITOR, EditorCommand};
pub use headless::export_all;

/// A view to start with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartTab {
    Report,
    Maintainability,
    Insights,
    Map,
}

pub struct Options {
    /// Cargo project directory or single `.rs` file; `None` shows the start screen.
    pub path: Option<PathBuf>,
    pub editor: EditorCommand,
    /// Function to select after loading (qualified path or a `::`-suffix of it).
    pub select: Option<String>,
    /// Start with the thread overview in this mode (`graph`,
    /// `communication`, `functions`).
    pub threads: Option<String>,
    /// Start with the module call graph; a non-empty value opens that module.
    pub callgraph: Option<String>,
    /// Expression level for whole functions from the start.
    pub expressions: bool,
    /// Start with this tab instead of the diagram.
    pub tab: Option<StartTab>,
    /// Dark or light colors; `None`: as last time or as the system has it.
    pub dark: Option<bool>,
    /// Write a picture of the window to this PNG file once everything is
    /// shown, and quit.
    pub screenshot: Option<PathBuf>,
}

pub fn run(options: Options) -> eframe::Result {
    let native = eframe::NativeOptions {
        viewport: window_frame::viewport(
            egui::ViewportBuilder::default()
                .with_title("RustView")
                .with_inner_size([1600.0, 1000.0]),
        ),
        // A picture always has the size above.
        persist_window: options.screenshot.is_none(),
        ..Default::default()
    };
    eframe::run_native(
        "RustView",
        native,
        Box::new(move |cc| Ok(Box::new(app::App::new(cc, options)))),
    )
}
