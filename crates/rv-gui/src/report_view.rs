//! The Markdown outputs (`--report`, `--maintainability`, `--insights`) as tabs:
//! formatted, with `file:line` locations and function names as links.

use egui::{RichText, Ui};
use rv_ir::{FileId, FnId, Project};

use crate::loader::Analysis;

mod parse;

use parse::{Block, BlockKind, Seg, base_dir, parse};

pub enum ReportAction {
    None,
    /// A `file:line` location was clicked.
    Goto(FileId, u32),
    /// A function name was clicked.
    ShowFn(FnId),
}

/// Which text a [`ReportView`] shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReportKind {
    /// Threads, communication, modules and hot spots.
    Report,
    /// Score and the functions, files and module cycles over their targets.
    Maintainability,
    /// Hot spots, duplicates, panics and more, beside the score.
    Insights,
}

impl ReportKind {
    /// Name in messages and file names, and the command line option.
    fn name(self) -> &'static str {
        match self {
            ReportKind::Report => "report",
            ReportKind::Maintainability => "maintainability",
            ReportKind::Insights => "insights",
        }
    }

    fn text(self, project: &Project, analysis: &Analysis) -> String {
        match self {
            ReportKind::Report => analysis.report.clone(),
            ReportKind::Maintainability => {
                rv_analysis::maintainability_report(project, &analysis.maintainability)
            }
            ReportKind::Insights => rv_analysis::insights_report(project, &analysis.insights),
        }
    }
}

pub struct ReportView {
    kind: ReportKind,
    /// Project generation the report was made for.
    generation: Option<u64>,
    text: String,
    blocks: Vec<Block>,
}

impl ReportView {
    pub fn new(kind: ReportKind) -> Self {
        ReportView {
            kind,
            generation: None,
            text: String::new(),
            blocks: Vec::new(),
        }
    }

    pub fn ui(
        &mut self,
        ui: &mut Ui,
        project: &Project,
        analysis: &Analysis,
        generation: u64,
    ) -> ReportAction {
        self.update(project, analysis, generation);
        let mut action = ReportAction::None;
        egui::ScrollArea::vertical()
            .id_salt(self.kind.name())
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_max_width(ui.available_width().min(1100.0));
                for (i, block) in self.blocks.iter().enumerate() {
                    if let Some(a) = draw_block(ui, block, i) {
                        action = a;
                    }
                }
            });
        action
    }

    /// Makes the text for this version of the project if it is not there yet;
    /// needed before [`Self::copy`] and [`Self::save`], which may come first.
    pub fn update(&mut self, project: &Project, analysis: &Analysis, generation: u64) {
        if self.generation == Some(generation) {
            return;
        }
        let started = std::time::Instant::now();
        self.text = self.kind.text(project, analysis);
        self.blocks = parse(project, &self.text);
        self.generation = Some(generation);
        log::info!("{} generated in {:?}", self.kind.name(), started.elapsed());
    }

    /// Puts the Markdown into the clipboard; returns a message.
    pub fn copy(&self, ctx: &egui::Context) -> String {
        ctx.copy_text(self.text.clone());
        format!("{} copied to the clipboard", self.kind.name())
    }

    /// Asks for a file and saves the Markdown; returns a message.
    pub fn save(&self, project: &Project) -> Option<String> {
        let name = base_dir(&project.root)
            .file_name()
            .map(|n| crate::export::file_name(&n.to_string_lossy()) + "_")
            .unwrap_or_default();
        let path = rfd::FileDialog::new()
            .set_title(format!("Save {}", self.kind.name()))
            .set_file_name(format!("{name}{}.md", self.kind.name()))
            .add_filter("Markdown", &["md"])
            .save_file()?;
        Some(match std::fs::write(&path, &self.text) {
            Ok(()) => format!("saved {}", path.display()),
            Err(e) => format!("could not save {}: {e}", path.display()),
        })
    }
}

/// `index` is the position of the block in the text (for widget ids).
fn draw_block(ui: &mut Ui, block: &Block, index: usize) -> Option<ReportAction> {
    let mut action = None;
    let segs = &block.segs;
    match &block.kind {
        BlockKind::Table(rows) => action = draw_table(ui, rows, index),
        BlockKind::Gap => {
            ui.add_space(6.0);
        }
        BlockKind::Title => {
            ui.horizontal_wrapped(|ui| action = draw_segs(ui, segs, Some(22.0), true));
        }
        BlockKind::Heading => {
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| action = draw_segs(ui, segs, Some(18.0), true));
            ui.separator();
        }
        BlockKind::Subheading => {
            ui.horizontal_wrapped(|ui| action = draw_segs(ui, segs, Some(15.0), true));
        }
        BlockKind::Item(level) => {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.add_space(8.0 + 18.0 * *level as f32);
                ui.label(if *level == 0 { "•  " } else { "◦  " });
                action = draw_segs(ui, segs, None, false);
            });
        }
        BlockKind::Paragraph => {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                action = draw_segs(ui, segs, None, false);
            });
        }
    }
    action
}

fn draw_table(ui: &mut Ui, rows: &[Vec<Vec<Seg>>], index: usize) -> Option<ReportAction> {
    let mut action = None;
    let table = egui::Grid::new(("report_table", index))
        .striped(true)
        .spacing([18.0, 4.0]);
    // A wide table scrolls by itself and does not widen the text below.
    egui::ScrollArea::horizontal()
        .id_salt(("report_table_scroll", index))
        .show(ui, |ui| {
            table.show(ui, |ui| {
                for (r, row) in rows.iter().enumerate() {
                    for cell in row {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            action = draw_segs(ui, cell, None, r == 0).or(action.take());
                        });
                    }
                    ui.end_row();
                }
            })
        });
    action
}

/// The segments of a block in a row; `size` and `strong` are those of
/// headings. Returns what a clicked link asks for.
fn draw_segs(ui: &mut Ui, segs: &[Seg], size: Option<f32>, strong: bool) -> Option<ReportAction> {
    let mut action = None;
    let sized = |t: RichText| match size {
        Some(s) => t.size(s),
        None => t,
    };
    for seg in segs {
        match seg {
            Seg::Text(t) => {
                let t = sized(RichText::new(t));
                ui.label(if strong { t.strong() } else { t });
            }
            Seg::Bold(t) => {
                ui.label(sized(RichText::new(t).strong()));
            }
            Seg::Code(t, None) => {
                ui.label(sized(RichText::new(t).code()));
            }
            Seg::Code(t, Some(f)) => {
                let link = ui.link(sized(RichText::new(t).code()));
                if link.on_hover_text("show the function").clicked() {
                    action = Some(ReportAction::ShowFn(*f));
                }
            }
            Seg::Loc(t, file, line) => {
                let link = ui.link(t.as_str());
                if link.on_hover_text("show in the code").clicked() {
                    action = Some(ReportAction::Goto(*file, *line));
                }
            }
        }
    }
    action
}
