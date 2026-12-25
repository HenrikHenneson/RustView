//! The code map: every file as an area as large as its code, grouped by
//! package, shaded by one measure. Shows at a glance where the weight of a
//! project lies and where its trouble is.

use egui::{Align2, Color32, FontId, Painter, Rect, Response, Sense, Stroke, StrokeKind, Ui, vec2};
use rv_analysis::insights::{FileInsight, Insights, package_of};
use rv_ir::{FileId, Project};

use crate::widgets::header_line;

mod squarify;

use squarify::squarify;

/// Space between areas.
const GAP: f32 = 2.0;
/// Height of a package's name above its files.
const TITLE: f32 = 18.0;
const FONT: f32 = 11.5;
const LEGEND: egui::Vec2 = vec2(140.0, 12.0);
/// One hue from "near zero" to "most", on light and on dark ground.
const RAMP: [Color32; 7] = [
    Color32::from_rgb(0xcc, 0xe3, 0xfd),
    Color32::from_rgb(0x9d, 0xc8, 0xf7),
    Color32::from_rgb(0x6a, 0xab, 0xf1),
    Color32::from_rgb(0x33, 0x8c, 0xed),
    Color32::from_rgb(0x23, 0x70, 0xcd),
    Color32::from_rgb(0x17, 0x57, 0xac),
    Color32::from_rgb(0x0e, 0x3d, 0x7e),
];

/// The measure the areas are shaded by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shade {
    #[default]
    Heat,
    Complexity,
    Commits,
    Duplicates,
    Panics,
}

impl Shade {
    fn label(self) -> &'static str {
        match self {
            Shade::Heat => "complexity × commits",
            Shade::Complexity => "complexity",
            Shade::Commits => "commits",
            Shade::Duplicates => "duplicated lines in %",
            Shade::Panics => "places that can panic",
        }
    }

    fn value(self, f: &FileInsight) -> f32 {
        match self {
            Shade::Heat => f.heat() as f32,
            Shade::Complexity => f.complexity as f32,
            Shade::Commits => f.churn.commits as f32,
            Shade::Duplicates => 100.0 * f.duplicated as f32 / f.lines.max(1) as f32,
            Shade::Panics => f.panics as f32,
        }
    }

    fn needs_history(self) -> bool {
        matches!(self, Shade::Heat | Shade::Commits)
    }
}

#[derive(Default)]
pub struct MapView {
    pub shade: Shade,
}

impl MapView {
    /// Returns the file that was clicked; `shown` is framed.
    pub fn ui(
        &self,
        ui: &mut Ui,
        project: &Project,
        insights: &Insights,
        shown: Option<FileId>,
    ) -> Option<FileId> {
        let max = insights
            .files
            .iter()
            .map(|f| self.shade.value(f))
            .fold(0.0, f32::max);
        let width = ui.available_width();
        self.header(ui, max, insights.period.is_some());

        let (canvas, response) =
            ui.allocate_exact_size(vec2(width, ui.available_height()), Sense::click());
        let painter = ui.painter_at(canvas);
        let dark = ui.visuals().dark_mode;
        painter.rect_filled(canvas, 0.0, ui.visuals().extreme_bg_color);
        let areas = areas(project, insights, canvas.shrink(GAP));
        for (package, rect) in &areas.packages {
            let name = &project.packages[*package].name;
            let title = Rect::from_min_size(rect.min, vec2(rect.width(), TITLE));
            text(&painter, title, name, ui.visuals().strong_text_color());
        }
        for (f, rect) in &areas.files {
            let color = shade_color(self.shade.value(f), max, dark);
            painter.rect_filled(*rect, 2.0, color);
            let path = &project.file(f.file).path;
            text(&painter, *rect, &file_label(path), ink_on(color));
            if shown == Some(f.file) {
                let stroke = Stroke::new(2.0, ui.visuals().strong_text_color());
                painter.rect_stroke(*rect, 2.0, stroke, StrokeKind::Inside);
            }
        }
        let hovered = response
            .hover_pos()
            .and_then(|at| areas.files.iter().find(|(_, r)| r.contains(at)));
        let clicked = response.clicked();
        if let Some((f, rect)) = hovered {
            let stroke = Stroke::new(1.0, ui.visuals().strong_text_color());
            painter.rect_stroke(*rect, 2.0, stroke, StrokeKind::Inside);
            tooltip(response, project, f);
        }
        hovered.filter(|_| clicked).map(|(f, _)| f.file)
    }

    /// What area and shade mean, with the scale.
    fn header(&self, ui: &mut Ui, max: f32, history: bool) {
        header_line(ui, |ui| {
            ui.weak("area: lines · shade:");
            ui.label(self.shade.label());
            if self.shade.needs_history() && !history {
                let color = ui.visuals().warn_fg_color;
                ui.colored_label(color, "no git history found");
                return;
            }
            ui.weak("0");
            legend(ui);
            ui.weak(format!("{max:.0}"));
            ui.weak("· click: show the file");
        });
    }
}

struct Areas<'a> {
    packages: Vec<(usize, Rect)>,
    files: Vec<(&'a FileInsight, Rect)>,
}

/// The largest package and in it the largest file first.
fn areas<'a>(project: &Project, insights: &'a Insights, canvas: Rect) -> Areas<'a> {
    let mut packages: Vec<(usize, u32)> = insights
        .packages
        .iter()
        .map(|p| (p.package, p.lines))
        .collect();
    packages.sort_by_key(|&(_, lines)| std::cmp::Reverse(lines));
    let sizes: Vec<f32> = packages.iter().map(|&(_, lines)| lines as f32).collect();
    let mut out = Areas {
        packages: Vec::new(),
        files: Vec::new(),
    };
    for (&(package, _), rect) in packages.iter().zip(squarify(&sizes, canvas)) {
        let rect = rect.shrink(GAP);
        let mut files: Vec<&FileInsight> = insights
            .files
            .iter()
            .filter(|f| f.lines > 0 && package_of(project, f.file) == Some(package))
            .collect();
        files.sort_by_key(|f| std::cmp::Reverse(f.lines));
        let sizes: Vec<f32> = files.iter().map(|f| f.lines as f32).collect();
        let mut inner = rect;
        inner.min.y = (inner.min.y + TITLE).min(inner.max.y);
        let rects = squarify(&sizes, inner).into_iter();
        out.files
            .extend(files.into_iter().zip(rects.map(|r| r.shrink(GAP / 2.0))));
        out.packages.push((package, rect));
    }
    out
}

/// The scale is by square root: most files are far below the maximum and
/// would all look alike otherwise. The legend has the same scale.
fn shade_color(value: f32, max: f32, dark: bool) -> Color32 {
    let part = if max > 0.0 { (value / max).sqrt() } else { 0.0 };
    ramp(part, dark)
}

fn ramp(part: f32, dark: bool) -> Color32 {
    let part = part.clamp(0.0, 1.0);
    // Little recedes into the background, much stands out.
    let at = if dark { 1.0 - part } else { part } * (RAMP.len() - 1) as f32;
    let low = (at as usize).min(RAMP.len() - 2);
    RAMP[low].lerp_to_gamma(RAMP[low + 1], at - low as f32)
}

/// Black or white, whichever is easier to read on `fill`.
fn ink_on(fill: Color32) -> Color32 {
    // Above this luminance black has the higher contrast.
    if egui::Rgba::from(fill).intensity() > 0.18 {
        Color32::from_gray(15)
    } else {
        Color32::WHITE
    }
}

fn legend(ui: &mut Ui) {
    let (rect, response) = ui.allocate_exact_size(LEGEND, Sense::hover());
    let dark = ui.visuals().dark_mode;
    let steps = 28;
    let step = vec2(rect.width() / steps as f32, rect.height());
    for i in 0..steps {
        let min = rect.min + vec2(step.x * i as f32, 0.0);
        let color = ramp(i as f32 / (steps - 1) as f32, dark);
        ui.painter()
            .rect_filled(Rect::from_min_size(min, step), 0.0, color);
    }
    response.on_hover_text("Square root scale: the middle is a quarter of the maximum.");
}

/// `name.rs`, with its folder if the name alone says nothing.
fn file_label(path: &std::path::Path) -> String {
    let part = |p: Option<&std::ffi::OsStr>| p.unwrap_or_default().to_string_lossy().into_owned();
    let name = part(path.file_name());
    if !matches!(name.as_str(), "mod.rs" | "lib.rs" | "main.rs") {
        return name;
    }
    format!("{}/{name}", part(path.parent().and_then(|p| p.file_name())))
}

/// `label` at the top left of `rect`, if it fits.
fn text(painter: &Painter, rect: Rect, label: &str, color: Color32) {
    let galley = painter.layout_no_wrap(label.to_string(), FontId::proportional(FONT), color);
    let room = rect.shrink2(vec2(4.0, 2.0));
    if galley.size().x <= room.width() && galley.size().y <= room.height() {
        painter.galley(
            Align2::LEFT_TOP.anchor_size(room.min, galley.size()).min,
            galley,
            color,
        );
    }
}

fn tooltip(response: Response, project: &Project, f: &FileInsight) {
    response.on_hover_ui_at_pointer(|ui| {
        let path = &project.file(f.file).path;
        let shown = path.strip_prefix(&project.root).unwrap_or(path);
        ui.strong(shown.display().to_string());
        egui::Grid::new("map_tooltip").show(ui, |ui| {
            for (name, value) in [
                ("lines", f.lines.to_string()),
                ("complexity", f.complexity.to_string()),
                ("commits", f.churn.commits.to_string()),
                ("duplicated lines", f.duplicated.to_string()),
                ("can panic", f.panics.to_string()),
                ("unsafe blocks", f.unsafe_blocks.to_string()),
            ] {
                ui.weak(name);
                ui.label(value);
                ui.end_row();
            }
        });
    });
}
