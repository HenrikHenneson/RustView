//! The application window: its state, and per frame the polling of the
//! loader followed by one call per panel.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::Ui;
use rv_ir::{FnId, Project};

use crate::callgraph_view::CallGraphView;
use crate::code_view::CodeView;
use crate::diagram::DiagramView;
use crate::editor::EditorCommand;
use crate::highlight::Highlighter;
use crate::loader::{Analysis, Loader};
use crate::map_view::MapView;
use crate::report_view::{ReportKind, ReportView};
use crate::screenshot::Screenshot;
use crate::threads::ThreadsView;
use crate::tree::TreeView;

mod chrome;
mod commands;
mod panels;
mod project;
#[cfg(test)]
mod tests;
mod views;

use commands::Action;
use panels::Panels;
use views::CenterTab;

/// Key of the recent projects in the storage of eframe.
const RECENT_KEY: &str = "recent_projects";

pub struct App {
    ctx: egui::Context,
    loader: Loader,
    /// Most recently opened first.
    recent: Vec<PathBuf>,
    actions: Vec<Action>,
    editor: EditorCommand,
    project: Option<Arc<Project>>,
    /// Of `project`; there a moment later.
    analysis: Option<Box<Analysis>>,
    load_error: Option<String>,
    load_time: Duration,
    /// Incremented for every adopted project version (invalidates layouts).
    generation: u64,
    diagram: DiagramView,
    threads: ThreadsView,
    callgraph: CallGraphView,
    report: ReportView,
    maintainability: ReportView,
    insights: ReportView,
    map: MapView,
    center: CenterTab,
    /// The text the tab "Reports" shows.
    text_tab: CenterTab,
    /// The open tab of the ribbon in the last frame.
    ribbon_tab: &'static str,
    panels: Panels,
    /// The start page is shown although a project is open.
    show_start: bool,
    selected: Option<FnId>,
    tree: TreeView,
    code: CodeView,
    highlighter: Highlighter,
    show_diagnostics: bool,
    /// Shown in the status bar, with the time it was set.
    message: Option<(String, Instant)>,
    screenshot: Option<Screenshot>,
    /// From `--select`, applied after the first load.
    initial_selection: Option<String>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, options: crate::Options) -> Self {
        let recent = cc
            .storage
            .and_then(|s| eframe::get_value::<Vec<PathBuf>>(s, RECENT_KEY))
            .unwrap_or_default();
        let center = CenterTab::at_start(&options);
        if let Some(dark) = options.dark {
            cc.egui_ctx.set_theme(if dark {
                egui::Theme::Dark
            } else {
                egui::Theme::Light
            });
        }
        // The commands of the view one starts with are at hand.
        let ribbon_tab = match center {
            CenterTab::Diagram => views::HOME,
            view => view.ribbon(),
        };
        views::select_ribbon_tab(&cc.egui_ctx, ribbon_tab);
        let mut app = App {
            ctx: cc.egui_ctx.clone(),
            loader: Loader::new(cc.egui_ctx.clone()),
            recent,
            actions: Vec::new(),
            editor: options.editor,
            initial_selection: options.select,
            project: None,
            analysis: None,
            load_error: None,
            load_time: Duration::ZERO,
            generation: 0,
            diagram: DiagramView::with_expressions(options.expressions),
            threads: ThreadsView::starting_in(options.threads.as_deref()),
            center,
            text_tab: if center.is_text() {
                center
            } else {
                CenterTab::Report
            },
            ribbon_tab,
            panels: Panels::default(),
            show_start: false,
            map: MapView::default(),
            callgraph: CallGraphView::opening(options.callgraph.as_deref()),
            report: ReportView::new(ReportKind::Report),
            maintainability: ReportView::new(ReportKind::Maintainability),
            insights: ReportView::new(ReportKind::Insights),
            selected: None,
            tree: TreeView::default(),
            code: CodeView::default(),
            highlighter: Highlighter::new(cc.egui_ctx.clone()),
            show_diagnostics: false,
            message: None,
            screenshot: options.screenshot.map(Screenshot::new),
        };
        if let Some(path) = options.path {
            app.open_project(path);
        }
        app
    }

    /// The start screen is shown until a project is loaded or loading.
    fn shows_welcome(&self) -> bool {
        let loading = self.loader.path().is_some() && self.load_error.is_none();
        self.show_start || (self.project.is_none() && !loading)
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.poll_loader();
        self.dropped_files(ui);
        chrome::fix_tiny_window(ui.ctx());
        crate::window_frame::resize_border(ui.ctx());

        let bare = egui::Frame::NONE;
        egui::Panel::top("ribbon_panel")
            .frame(bare)
            .show(ui, |ui| self.ribbon(ui));
        egui::Panel::bottom("status_bar").show(ui, |ui| self.status_bar(ui));

        if self.shows_welcome() {
            egui::CentralPanel::default().show(ui, |ui| self.welcome(ui));
        } else {
            if self.panels.side {
                self.side_panel(ui);
            }
            // Without a file there would only be an empty column.
            if self.panels.code && self.code.file.is_some() {
                let action = self.code_panel(ui);
                self.apply_code_action(action);
            }
            let frame = bare.fill(ui.visuals().panel_fill);
            egui::CentralPanel::default()
                .frame(frame)
                .show(ui, |ui| self.viewport(ui));
            self.diagnostics_window(ui.ctx());
        }
        self.drop_overlay(ui);
        self.run_actions();
        if let Some(screenshot) = &mut self.screenshot {
            let ready = self.analysis.is_some() || self.load_error.is_some();
            screenshot.advance(ui.ctx(), ready);
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        if self.screenshot.is_none() {
            eframe::set_value(storage, RECENT_KEY, &self.recent);
        }
    }

    /// A picture taken from the command line leaves no settings behind.
    fn persist_egui_memory(&self) -> bool {
        self.screenshot.is_none()
    }
}
