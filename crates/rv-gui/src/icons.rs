//! Icons of the views, drawn on the same 24 × 24 grid as those of `werkbank`.

use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, pos2, vec2};

/// Maps the grid to the rect of the icon.
struct Grid<'a> {
    painter: &'a Painter,
    origin: Pos2,
    unit: f32,
}

impl<'a> Grid<'a> {
    fn new(painter: &'a Painter, rect: Rect) -> Self {
        let side = rect.width().min(rect.height());
        Grid {
            painter,
            origin: rect.center() - vec2(side, side) / 2.0,
            unit: side / 24.0,
        }
    }

    fn at(&self, x: f32, y: f32) -> Pos2 {
        self.origin + vec2(x, y) * self.unit
    }

    fn stroke(&self, color: Color32) -> Stroke {
        Stroke::new((1.6 * self.unit).max(1.0), color)
    }

    fn line(&self, points: &[(f32, f32)], color: Color32) {
        let points = points.iter().map(|&(x, y)| self.at(x, y)).collect();
        self.painter.add(Shape::line(points, self.stroke(color)));
    }

    /// `r`: left, top, right, bottom.
    fn rect(&self, r: [f32; 4], color: Color32) {
        let rect = Rect::from_min_max(self.at(r[0], r[1]), self.at(r[2], r[3]));
        let fill = color.gamma_multiply(0.18);
        self.painter.rect(
            rect,
            1.5 * self.unit,
            fill,
            self.stroke(color),
            StrokeKind::Middle,
        );
    }
}

/// Nested frames with a wire.
pub fn diagram(painter: &Painter, rect: Rect, ink: Color32, accent: Color32) {
    let g = Grid::new(painter, rect);
    g.rect([3.0, 4.0, 21.0, 20.0], ink);
    g.rect([7.0, 9.0, 12.0, 15.0], accent);
    g.line(&[(12.0, 12.0), (17.5, 12.0)], accent);
}

/// Lanes side by side, one started by the other.
pub fn threads(painter: &Painter, rect: Rect, ink: Color32, accent: Color32) {
    let g = Grid::new(painter, rect);
    g.line(&[(5.0, 3.0), (5.0, 21.0)], ink);
    g.line(&[(5.0, 8.0), (12.0, 8.0), (12.0, 21.0)], accent);
    g.line(&[(5.0, 13.0), (19.0, 13.0), (19.0, 21.0)], accent);
}

/// Boxes in layers.
pub fn call_graph(painter: &Painter, rect: Rect, ink: Color32, accent: Color32) {
    let g = Grid::new(painter, rect);
    g.line(&[(8.0, 12.0), (16.0, 6.0)], ink);
    g.line(&[(8.0, 12.0), (16.0, 18.0)], ink);
    g.rect([2.5, 9.0, 8.5, 15.0], accent);
    g.rect([15.5, 3.0, 21.5, 9.0], ink);
    g.rect([15.5, 15.0, 21.5, 21.0], ink);
}

/// A treemap.
pub fn map(painter: &Painter, rect: Rect, ink: Color32, accent: Color32) {
    let g = Grid::new(painter, rect);
    g.rect([3.0, 4.0, 12.0, 20.0], accent);
    g.rect([14.0, 4.0, 21.0, 11.0], ink);
    g.rect([14.0, 13.0, 21.0, 20.0], ink);
}

/// A flame: what is complex and changes often.
pub fn heat(painter: &Painter, rect: Rect, _ink: Color32, accent: Color32) {
    let g = Grid::new(painter, rect);
    let flame = [
        (12.0, 3.0),
        (17.0, 9.0),
        (18.5, 14.5),
        (16.0, 19.5),
        (12.0, 21.0),
        (8.0, 19.5),
        (5.5, 14.5),
        (8.0, 11.0),
        (10.0, 12.0),
        (12.0, 3.0),
    ];
    g.line(&flame, accent);
}

/// `ƒ`: a function in the tree.
pub fn function(painter: &Painter, rect: Rect, _ink: Color32, accent: Color32) {
    let font = egui::FontId::monospace(rect.height() * 0.8);
    let center = egui::Align2::CENTER_CENTER;
    painter.text(rect.center(), center, "ƒ", font, accent);
}

fn arrow(painter: &Painter, rect: Rect, ink: Color32, down: bool) {
    let g = Grid::new(painter, rect);
    let turn = |x: f32, y: f32| if down { (y, x) } else { (x, y) };
    g.line(&[turn(4.0, 12.0), turn(20.0, 12.0)], ink);
    g.line(&[turn(14.0, 6.0), turn(20.0, 12.0), turn(14.0, 18.0)], ink);
}

pub fn down(painter: &Painter, rect: Rect, _ink: Color32, accent: Color32) {
    arrow(painter, rect, accent, true);
}

pub fn right(painter: &Painter, rect: Rect, _ink: Color32, accent: Color32) {
    arrow(painter, rect, accent, false);
}

/// The window with one of its panels filled; `r` as in [`Grid::rect`].
fn panel(painter: &Painter, rect: Rect, (ink, accent): (Color32, Color32), r: [f32; 4]) {
    let g = Grid::new(painter, rect);
    g.rect([3.0, 4.0, 21.0, 20.0], ink);
    let filled = Rect::from_min_max(g.at(r[0], r[1]), g.at(r[2], r[3]));
    painter.rect_filled(filled, 0.0, accent);
}

pub fn left_panel(painter: &Painter, rect: Rect, ink: Color32, accent: Color32) {
    panel(painter, rect, (ink, accent), [4.0, 5.0, 9.0, 19.0]);
}

pub fn lower_panel(painter: &Painter, rect: Rect, ink: Color32, accent: Color32) {
    panel(painter, rect, (ink, accent), [4.0, 13.0, 10.0, 19.0]);
}

pub fn right_panel(painter: &Painter, rect: Rect, ink: Color32, accent: Color32) {
    panel(painter, rect, (ink, accent), [14.0, 5.0, 20.0, 19.0]);
}

/// Plus or minus in a circle.
fn zoom(painter: &Painter, rect: Rect, ink: Color32, plus: bool) {
    let g = Grid::new(painter, rect);
    let middle = pos2(rect.center().x, rect.center().y);
    painter.circle_stroke(middle, 8.0 * g.unit, g.stroke(ink));
    g.line(&[(8.5, 12.0), (15.5, 12.0)], ink);
    if plus {
        g.line(&[(12.0, 8.5), (12.0, 15.5)], ink);
    }
}

pub fn zoom_in(painter: &Painter, rect: Rect, ink: Color32, _accent: Color32) {
    zoom(painter, rect, ink, true);
}

pub fn zoom_out(painter: &Painter, rect: Rect, ink: Color32, _accent: Color32) {
    zoom(painter, rect, ink, false);
}
