//! The views of the viewport and the tab of the ribbon each belongs to.

use werkbank::Ribbon;

use super::App;
use crate::StartTab;
use crate::report_view::ReportView;

pub(super) const RIBBON_ID: &str = "ribbon";
/// The tab of the ribbon that belongs to no view.
pub(super) const HOME: &str = "home";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CenterTab {
    Diagram,
    Threads,
    CallGraph,
    Map,
    Report,
    Maintainability,
    Insights,
}

impl CenterTab {
    pub(super) fn at_start(options: &crate::Options) -> Self {
        match options.tab {
            Some(StartTab::Report) => CenterTab::Report,
            Some(StartTab::Maintainability) => CenterTab::Maintainability,
            Some(StartTab::Insights) => CenterTab::Insights,
            Some(StartTab::Map) => CenterTab::Map,
            None if options.callgraph.is_some() => CenterTab::CallGraph,
            None if options.threads.is_some() => CenterTab::Threads,
            None => CenterTab::Diagram,
        }
    }

    pub(super) fn is_text(self) -> bool {
        matches!(
            self,
            CenterTab::Report | CenterTab::Maintainability | CenterTab::Insights
        )
    }

    /// The tab of the ribbon with the commands of the view.
    pub(super) fn ribbon(self) -> &'static str {
        match self {
            CenterTab::Diagram => "diagram",
            CenterTab::Threads => "threads",
            CenterTab::CallGraph => "calls",
            CenterTab::Map => "map",
            _ => "texts",
        }
    }

    /// The view a tab of the ribbon opens; `text` for the reports.
    pub(super) fn of_ribbon(tab: &str, text: CenterTab) -> Option<Self> {
        [
            CenterTab::Diagram,
            CenterTab::Threads,
            CenterTab::CallGraph,
            CenterTab::Map,
            text,
        ]
        .into_iter()
        .find(|v| v.ribbon() == tab)
    }
}

pub(super) fn select_ribbon_tab(ctx: &egui::Context, tab: &'static str) {
    Ribbon::select(ctx, RIBBON_ID, tab);
}

impl App {
    /// Shows a view. The ribbon follows, unless it is on the first tab,
    /// which is there to go from view to view.
    pub(super) fn show_view(&mut self, view: CenterTab) {
        self.center = view;
        self.show_start = false;
        if view.is_text() {
            self.text_tab = view;
        }
        if self.ribbon_tab != HOME && self.ribbon_tab != view.ribbon() {
            self.ribbon_tab = view.ribbon();
            select_ribbon_tab(&self.ctx, view.ribbon());
        }
    }

    /// The view of one of the texts.
    pub(super) fn text_view(&mut self, tab: CenterTab) -> &mut ReportView {
        match tab {
            CenterTab::Maintainability => &mut self.maintainability,
            CenterTab::Insights => &mut self.insights,
            _ => &mut self.report,
        }
    }
}
