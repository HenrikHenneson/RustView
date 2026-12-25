//! The panels with the views: sidebar, code, and the viewport in the
//! middle. Each draws its view and applies what the user did there.

use egui::Ui;

use super::App;
use super::views::CenterTab;
use crate::callgraph_view::CallGraphAction;
use crate::code_view::CodeAction;
use crate::diagram::DiagramAction;
use crate::report_view::ReportAction;
use crate::threads::ThreadsAction;
use crate::tree::TreeAction;
use crate::widgets::loading;

/// Which panels are open around the viewport.
pub(super) struct Panels {
    pub(super) side: bool,
    /// Below the tree.
    pub(super) details: bool,
    pub(super) code: bool,
}

impl Default for Panels {
    fn default() -> Self {
        Panels {
            side: true,
            details: true,
            code: true,
        }
    }
}

impl App {
    /// The sidebar: the tree and below it the details of the selection.
    pub(super) fn side_panel(&mut self, ui: &mut Ui) {
        let mut tree = TreeAction::None;
        let mut details = None;
        // Panels remember the width their content used, so the content has
        // to claim the full width or the panel shrinks to fit it.
        egui::Panel::left("side_panel")
            .resizable(true)
            .default_size(320.0)
            .min_size(200.0)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                let Some(project) = &self.project else {
                    ui.spinner();
                    return;
                };
                let analysis = self.analysis.as_deref();
                if self.panels.details {
                    egui::Panel::bottom("details_panel")
                        .resizable(true)
                        .default_size(ui.available_height() * 0.45)
                        .min_size(80.0)
                        .show(ui, |ui| {
                            ui.set_min_height(ui.available_height());
                            details = crate::details::ui(ui, project, analysis, self.selected);
                        });
                }
                let limits = analysis.map(|a| &a.maintainability);
                tree = self
                    .tree
                    .ui(ui, project, limits, self.generation, self.selected);
            });
        self.apply_tree_action(tree);
        match details {
            Some(ReportAction::ShowFn(f)) => self.select(f),
            Some(ReportAction::Goto(file, line)) => self.goto_line(file, line),
            _ => {}
        }
    }

    /// Right panel: the source code. Its action is applied after all panels
    /// are drawn, see [`Self::apply_code_action`].
    pub(super) fn code_panel(&mut self, ui: &mut Ui) -> CodeAction {
        let mut action = CodeAction::None;
        egui::Panel::right("code_panel")
            .resizable(true)
            .default_size(620.0)
            .min_size(300.0)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                if let Some(p) = &self.project {
                    action = self.code.ui(ui, p, &mut self.highlighter);
                }
            });
        action
    }

    fn apply_tree_action(&mut self, action: TreeAction) {
        match action {
            TreeAction::None => {}
            TreeAction::Select(f) => self.select(f),
            TreeAction::Open(f) => {
                self.select(f);
                self.open_fn_in_editor(f);
            }
            TreeAction::OpenFile(file) => {
                if let Some(p) = &self.project {
                    self.code.show_file(p, file);
                }
            }
        }
    }

    pub(super) fn apply_code_action(&mut self, action: CodeAction) {
        match action {
            CodeAction::None => {}
            CodeAction::Clicked { line } => {
                // Show the innermost statement of the clicked line in the diagram.
                if let (Some(p), Some(f), Some(file)) =
                    (&self.project, self.selected, self.code.file)
                {
                    self.diagram.reveal_line(p, f, file, line);
                }
            }
            CodeAction::OpenInEditor { line, col } => {
                if let Some((p, file)) = self.project.as_ref().zip(self.code.file) {
                    let path = p.file(file).path.clone();
                    self.open_in_editor(path, line, col);
                }
            }
        }
    }

    /// The middle of the window: the chosen view, up to the edges.
    pub(super) fn viewport(&mut self, ui: &mut Ui) {
        match self.center {
            CenterTab::Diagram => self.diagram_panel(ui),
            CenterTab::Threads => self.threads_panel(ui),
            CenterTab::CallGraph => self.callgraph_panel(ui),
            CenterTab::Map => self.map_panel(ui),
            text => {
                egui::Frame::NONE
                    .inner_margin(egui::Margin::symmetric(14, 8))
                    .show(ui, |ui| self.report_panel(ui, text));
            }
        }
    }

    fn report_panel(&mut self, ui: &mut Ui, tab: CenterTab) {
        let generation = self.generation;
        let Some((project, analysis)) = self.project.clone().zip(self.analysis.take()) else {
            loading(ui);
            return;
        };
        let action = self.text_view(tab).ui(ui, &project, &analysis, generation);
        self.analysis = Some(analysis);
        match action {
            ReportAction::None => {}
            ReportAction::ShowFn(f) => self.select(f),
            // The text stays open, the code panel and diagram follow.
            ReportAction::Goto(file, line) => self.goto_line(file, line),
        }
    }

    fn map_panel(&mut self, ui: &mut Ui) {
        let (Some(project), Some(analysis)) = (&self.project, &self.analysis) else {
            loading(ui);
            return;
        };
        let shown = self.code.file;
        if let Some(file) = self.map.ui(ui, project, &analysis.insights, shown) {
            self.code.show_file(project, file);
        }
    }

    fn callgraph_panel(&mut self, ui: &mut Ui) {
        let Some(project) = &self.project else {
            loading(ui);
            return;
        };
        match self.callgraph.ui(ui, project, self.generation) {
            CallGraphAction::None => {}
            CallGraphAction::Message(msg) => self.show_message(msg),
            CallGraphAction::ShowFn(f) => {
                self.select(f);
                self.show_view(CenterTab::Diagram);
            }
        }
    }

    fn threads_panel(&mut self, ui: &mut Ui) {
        let Some(project) = &self.project else {
            loading(ui);
            return;
        };
        match self.threads.ui(ui, project, self.generation) {
            ThreadsAction::None => {}
            ThreadsAction::Message(msg) => self.show_message(msg),
            ThreadsAction::ShowFn(f) => {
                self.select(f);
                self.show_view(CenterTab::Diagram);
            }
            ThreadsAction::ShowNode(f, node) => {
                self.select(f);
                if let Some(project) = &self.project {
                    self.diagram.reveal_node(project, f, node);
                    if let Some(body) = &project.function(f).body {
                        let n = body.node(node);
                        self.code.show_span(project, n.span.clone(), n.head.clone());
                    }
                }
                self.show_view(CenterTab::Diagram);
            }
        }
    }

    fn diagram_panel(&mut self, ui: &mut Ui) {
        let Some(project) = &self.project else {
            loading(ui);
            return;
        };
        let Some(f) = self.selected else {
            ui.vertical_centered(|ui| {
                ui.add_space(ui.available_height() * 0.3);
                ui.heading("Select a function in the sidebar");
                ui.weak("Click: show diagram and source · Double click: open in editor");
            });
            return;
        };
        let action = self.diagram.ui(ui, project, self.generation, f);
        let Some(body) = &project.function(f).body else {
            return;
        };
        match action {
            DiagramAction::None => {}
            DiagramAction::Select(n) => {
                let node = body.node(n);
                self.code
                    .show_span(project, node.span.clone(), node.head.clone());
            }
            DiagramAction::Message(msg) => self.show_message(msg),
            DiagramAction::ShowSpan(span) => {
                self.code.show_span(project, span.clone(), span);
            }
            DiagramAction::Open(n) => {
                let head = body.node(n).head.clone();
                let path = project.file(head.file).path.clone();
                self.open_in_editor(path, head.start.line, head.start.col);
            }
        }
    }
}
