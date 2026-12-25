//! Details below the tree: the measures of the selected function, its risky
//! places and copies, who calls it and what it calls; without a selection
//! the numbers of the project.

use std::collections::BTreeSet;

use egui::{Color32, RichText, Sense, Ui, vec2};
use rv_analysis::insights::RiskKind;
use rv_analysis::maintainability::{FnMeasures, Level, Limits, Measure};
use rv_ir::{FileId, FnId, Project};

use crate::loader::Analysis;
use crate::report_view::ReportAction;
use crate::style::level_color;
use crate::widgets::mono_link;

/// Callers, callees and files listed.
const MAX_LIST: usize = 30;
const BAR: egui::Vec2 = vec2(70.0, 8.0);

pub fn ui(
    ui: &mut Ui,
    project: &Project,
    analysis: Option<&Analysis>,
    selected: Option<FnId>,
) -> Option<ReportAction> {
    egui::ScrollArea::vertical()
        .id_salt("details_scroll")
        .auto_shrink(false)
        .show(ui, |ui| {
            let Some(analysis) = analysis else {
                ui.weak("analyzing…");
                return None;
            };
            match selected {
                Some(f) => function_ui(ui, project, analysis, f),
                None => project_ui(ui, project, analysis),
            }
        })
        .inner
}

fn function_ui(ui: &mut Ui, project: &Project, a: &Analysis, f: FnId) -> Option<ReportAction> {
    let func = project.function(f);
    ui.label(RichText::new(&func.name).monospace().strong().size(15.0))
        .on_hover_text(&func.sig.text);
    let file = func.name_span.file;
    let mut action = location(ui, project, file, func.name_span.start.line);
    if let Some(m) = a.maintainability.functions.iter().find(|m| m.f == f) {
        measures(ui, m, &a.maintainability.limits);
    }
    action = action.or(risks(ui, a, f, file));
    action = action.or(copies(ui, project, a, f));

    let edges = || a.calls.edges.iter().filter(|e| e.caller != e.callee);
    let callers: BTreeSet<FnId> = edges()
        .filter(|e| e.callee == f)
        .map(|e| e.caller)
        .collect();
    let callees: BTreeSet<FnId> = edges()
        .filter(|e| e.caller == f)
        .map(|e| e.callee)
        .collect();
    action = action.or(functions(ui, project, "Called by", &callers));
    action.or(functions(ui, project, "Calls", &callees))
}

fn heading(ui: &mut Ui, text: impl Into<String>) {
    ui.add_space(6.0);
    ui.strong(text.into());
}

/// Path and line as a link to the code.
fn location(ui: &mut Ui, project: &Project, file: FileId, line: u32) -> Option<ReportAction> {
    let path = &project.file(file).path;
    let shown = path.strip_prefix(&project.root).unwrap_or(path).display();
    let link = egui::Link::new(format!("{shown}:{line}"));
    let clicked = ui.add(link).clicked();
    clicked.then_some(ReportAction::Goto(file, line))
}

/// Value, bar up to the limit and what it means, per measure.
fn measures(ui: &mut Ui, m: &FnMeasures, limits: &Limits) {
    ui.add_space(4.0);
    egui::Grid::new("details_measures")
        .spacing([10.0, 3.0])
        .show(ui, |ui| {
            for measure in Measure::ALL {
                let (value, limit) = (m.value(measure), limits.of(measure));
                let level = limit.level(value);
                ui.weak(measure.label());
                ui.label(value.to_string());
                bar(ui, value, limit.target, limit.max, level_color(ui, level));
                ui.weak(match level {
                    _ if level != Level::Ok && m.accepted().contains(measure) => "accepted",
                    Level::Ok => "",
                    Level::OverTarget => "over target",
                    Level::OverLimit => "over limit",
                })
                .on_hover_text(format!("target {}, limit {}", limit.target, limit.max));
                ui.end_row();
            }
        });
}

/// `value` on a track that ends at the limit, with a mark at the target.
fn bar(ui: &mut Ui, value: u32, target: u32, max: u32, color: Color32) {
    let (rect, response) = ui.allocate_exact_size(BAR, Sense::hover());
    let painter = ui.painter();
    let part = |v: u32| rect.width() * (v as f32 / max.max(1) as f32).min(1.0);
    painter.rect_filled(rect, 2.0, ui.visuals().extreme_bg_color);
    let filled = egui::Rect::from_min_size(rect.min, vec2(part(value), rect.height()));
    painter.rect_filled(filled, 2.0, color);
    let mark = ui.visuals().text_color();
    painter.vline(rect.left() + part(target), rect.y_range(), (1.0, mark));
    response.on_hover_text(format!("{value}, target {target}, limit {max}"));
}

/// Places that can panic and `unsafe` blocks, as links to their lines.
fn risks(ui: &mut Ui, a: &Analysis, f: FnId, file: FileId) -> Option<ReportAction> {
    let risks = a.insights.risks_of(f)?;
    let mut action = None;
    heading(ui, "Panics and unsafe");
    for kind in RiskKind::ALL.into_iter().filter(|&k| risks.count(k) > 0) {
        ui.horizontal_wrapped(|ui| {
            ui.weak(kind.label());
            for (line, _) in risks.sites.iter().filter(|(_, k)| *k == kind) {
                if ui.link(line.to_string()).clicked() {
                    action = Some(ReportAction::Goto(file, *line));
                }
            }
        });
    }
    action
}

/// The other places of duplicated code.
fn copies(ui: &mut Ui, project: &Project, a: &Analysis, f: FnId) -> Option<ReportAction> {
    let mut action = None;
    let others: BTreeSet<_> = a
        .insights
        .duplicates_of(f)
        .flat_map(|d| d.places.iter().filter(|p| p.f != f))
        .collect();
    if others.is_empty() {
        return None;
    }
    heading(ui, "Same code in");
    for p in others {
        let func = project.function(p.f);
        let text = format!("{} ({} lines)", func.name, p.lines());
        if mono_link(ui, text).on_hover_text(&func.qual_path).clicked() {
            action = Some(ReportAction::Goto(func.name_span.file, p.first));
        }
    }
    action
}

fn functions(
    ui: &mut Ui,
    project: &Project,
    title: &str,
    list: &BTreeSet<FnId>,
) -> Option<ReportAction> {
    let mut action = None;
    heading(ui, format!("{title} ({})", list.len()));
    for &f in list.iter().take(MAX_LIST) {
        let func = project.function(f);
        let link = egui::Link::new(RichText::new(&func.qual_path).monospace());
        if ui.add(link).clicked() {
            action = Some(ReportAction::ShowFn(f));
        }
    }
    if list.len() > MAX_LIST {
        ui.weak(format!("… {} more", list.len() - MAX_LIST));
    }
    action
}

/// The project as a whole and its hottest files.
fn project_ui(ui: &mut Ui, project: &Project, a: &Analysis) -> Option<ReportAction> {
    let score = a.maintainability.score();
    ui.label(RichText::new(format!("{} / 100", score.total)).size(22.0));
    ui.weak(format!("maintainability, grade {}", score.grade()));
    ui.add_space(4.0);
    let i = &a.insights;
    let panics: u32 = i.files.iter().map(|f| f.panics).sum();
    egui::Grid::new("details_project")
        .spacing([10.0, 3.0])
        .show(ui, |ui| {
            let mut row = |name: &str, value: String| {
                ui.weak(name);
                ui.label(value);
                ui.end_row();
            };
            row("over a limit", a.maintainability.violations().to_string());
            row("lines", i.lines().to_string());
            row("duplicated", format!("{:.1} %", i.duplicated_percent()));
            row("can panic", format!("{panics} places"));
            if let Some(p) = i.period {
                row("commits", format!("{} in {} days", p.commits, p.days));
            }
        });
    let mut action = None;
    let mut hot = i.hot_spots().take(8).peekable();
    if hot.peek().is_some() {
        heading(ui, "Hot spots");
    }
    for f in hot {
        action = action.or(location(ui, project, f.file, 1));
    }
    action
}
