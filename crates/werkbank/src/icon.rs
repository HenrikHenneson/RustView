//! Icons drawn in code.
//!
//! Strokes on a 24 × 24 grid, scaled to whatever size they are asked for, in
//! two colours: the ink of the label next to them and the accent for the one
//! part that says what the command is about. Code rather than image files
//! because they then follow the theme, stay sharp at every zoom and cost no
//! asset pipeline — and an application that needs something else passes its
//! own painter through [`Icon::Custom`].

use std::f32::consts::{FRAC_PI_2, TAU};

use egui::epaint::{CircleShape, PathShape, PathStroke};
use egui::{vec2, Color32, Painter, Pos2, Rect, Shape, Stroke};

/// A painter for an icon of the application's own: rect, ink, accent.
pub type Paint = fn(&Painter, Rect, Color32, Color32);

#[derive(Clone, Copy, Debug)]
pub enum Icon {
    None,
    // Files
    New,
    Open,
    Save,
    SaveAs,
    Import,
    Export,
    Report,
    Image,
    Table,
    Library,
    // Geometry
    Rectangle,
    Outline,
    Duplicate,
    Delete,
    Origin,
    Clip,
    Fill,
    Layers,
    Body,
    Edge,
    Probe,
    // Physics
    Material,
    Boundary,
    Contact,
    Temperature,
    Convection,
    HeatFlux,
    Power,
    Insulated,
    Radiation,
    // Computing and results
    Mesh,
    Solve,
    Stop,
    Field,
    Play,
    Pause,
    Study,
    Chart,
    Clock,
    // View and program
    Fit,
    Language,
    Theme,
    Zoom,
    Info,
    Settings,
    Check,
    Folder,
    Model,
    Search,
    Custom(Paint),
}

/// Draw `icon` into `rect`.
pub fn paint(painter: &Painter, rect: Rect, icon: Icon, ink: Color32, accent: Color32) {
    if let Icon::Custom(custom) = icon {
        custom(painter, rect, ink, accent);
        return;
    }
    let side = rect.width().min(rect.height());
    let unit = side / 24.0;
    let origin = rect.center() - vec2(side, side) / 2.0;
    let pen = Pen {
        painter,
        origin,
        unit,
        ink: Stroke::new((1.5 * unit).max(1.0), ink),
        accent: Stroke::new((1.8 * unit).max(1.0), accent),
        ink_fill: ink,
        accent_fill: accent,
    };
    draw(&pen, icon);
}

struct Pen<'a> {
    painter: &'a Painter,
    origin: Pos2,
    unit: f32,
    ink: Stroke,
    accent: Stroke,
    ink_fill: Color32,
    accent_fill: Color32,
}

impl Pen<'_> {
    /// The accent, thinned: the fill of the part an icon is about.
    fn tint(&self) -> Color32 {
        self.accent_fill.gamma_multiply(0.35)
    }

    fn p(&self, x: f32, y: f32) -> Pos2 {
        self.origin + vec2(x, y) * self.unit
    }

    fn line(&self, points: &[(f32, f32)], stroke: Stroke) {
        let points: Vec<Pos2> = points.iter().map(|&(x, y)| self.p(x, y)).collect();
        self.painter.add(Shape::Path(PathShape::line(
            points,
            PathStroke::from(stroke),
        )));
    }

    fn closed(&self, points: &[(f32, f32)], fill: Color32, stroke: Stroke) {
        let points: Vec<Pos2> = points.iter().map(|&(x, y)| self.p(x, y)).collect();
        self.painter
            .add(Shape::Path(PathShape::convex_polygon(points, fill, stroke)));
    }

    fn rect(&self, x0: f32, y0: f32, x1: f32, y1: f32, fill: Color32, stroke: Stroke) {
        let r = Rect::from_min_max(self.p(x0, y0), self.p(x1, y1));
        self.painter.rect(
            r,
            (1.5 * self.unit) as u8,
            fill,
            stroke,
            egui::StrokeKind::Middle,
        );
    }

    fn circle(&self, x: f32, y: f32, r: f32, fill: Color32, stroke: Stroke) {
        self.painter.add(Shape::Circle(CircleShape {
            center: self.p(x, y),
            radius: r * self.unit,
            fill,
            stroke,
        }));
    }

    fn arc(&self, x: f32, y: f32, r: f32, from: f32, to: f32, stroke: Stroke) {
        let steps = 24;
        let points: Vec<(f32, f32)> = (0..=steps)
            .map(|i| {
                let a = from + (to - from) * i as f32 / steps as f32;
                (x + r * a.cos(), y + r * a.sin())
            })
            .collect();
        self.line(&points, stroke);
    }

    fn arrow(&self, from: (f32, f32), to: (f32, f32), stroke: Stroke) {
        self.line(&[from, to], stroke);
        let d = vec2(to.0 - from.0, to.1 - from.1).normalized() * 3.5;
        let n = vec2(-d.y, d.x);
        self.line(
            &[
                (to.0 - d.x + n.x, to.1 - d.y + n.y),
                to,
                (to.0 - d.x - n.x, to.1 - d.y - n.y),
            ],
            stroke,
        );
    }

    fn page(&self) {
        self.line(
            &[
                (14.0, 3.0),
                (5.0, 3.0),
                (5.0, 21.0),
                (19.0, 21.0),
                (19.0, 8.0),
                (14.0, 3.0),
                (14.0, 8.0),
                (19.0, 8.0),
            ],
            self.ink,
        );
    }

    fn folder(&self) {
        self.line(
            &[
                (3.0, 19.0),
                (3.0, 5.0),
                (9.0, 5.0),
                (11.0, 7.5),
                (21.0, 7.5),
                (21.0, 19.0),
                (3.0, 19.0),
            ],
            self.ink,
        );
    }

    fn floppy(&self) {
        self.line(
            &[
                (4.0, 4.0),
                (17.0, 4.0),
                (20.0, 7.0),
                (20.0, 20.0),
                (4.0, 20.0),
                (4.0, 4.0),
            ],
            self.ink,
        );
        self.line(
            &[(8.0, 4.0), (8.0, 9.0), (15.0, 9.0), (15.0, 4.0)],
            self.ink,
        );
        self.rect(
            7.5,
            13.0,
            16.5,
            20.0,
            self.accent_fill.gamma_multiply(0.35),
            self.accent,
        );
    }

    fn tray(&self) {
        self.line(
            &[(4.0, 14.0), (4.0, 20.0), (20.0, 20.0), (20.0, 14.0)],
            self.ink,
        );
    }

    fn block(&self, x0: f32, y0: f32, x1: f32, y1: f32) {
        self.rect(x0, y0, x1, y1, Color32::TRANSPARENT, self.ink);
    }
}

/// Each group of the [`Icon`] list is drawn by its own function; this match
/// is the one place that has to know every icon, so a new one cannot be
/// forgotten.
fn draw(pen: &Pen, icon: Icon) {
    match icon {
        Icon::None | Icon::Custom(_) => {}
        Icon::New
        | Icon::Open
        | Icon::Folder
        | Icon::Save
        | Icon::SaveAs
        | Icon::Import
        | Icon::Export
        | Icon::Report
        | Icon::Image
        | Icon::Table
        | Icon::Library => draw_files(pen, icon),
        Icon::Rectangle
        | Icon::Outline
        | Icon::Duplicate
        | Icon::Delete
        | Icon::Origin
        | Icon::Clip
        | Icon::Fill
        | Icon::Layers
        | Icon::Body
        | Icon::Edge
        | Icon::Probe => draw_geometry(pen, icon),
        Icon::Material
        | Icon::Boundary
        | Icon::Contact
        | Icon::Temperature
        | Icon::Convection
        | Icon::HeatFlux
        | Icon::Power
        | Icon::Insulated
        | Icon::Radiation => draw_physics(pen, icon),
        Icon::Mesh
        | Icon::Solve
        | Icon::Play
        | Icon::Stop
        | Icon::Pause
        | Icon::Field
        | Icon::Study
        | Icon::Chart
        | Icon::Clock => draw_computing(pen, icon),
        Icon::Fit
        | Icon::Language
        | Icon::Theme
        | Icon::Zoom
        | Icon::Search
        | Icon::Info
        | Icon::Settings
        | Icon::Check
        | Icon::Model => draw_program(pen, icon),
    }
}

/// Files: documents, folders, the things that go in and out.
fn draw_files(pen: &Pen, icon: Icon) {
    match icon {
        Icon::New => {
            pen.page();
            pen.line(&[(12.0, 11.0), (12.0, 18.0)], pen.accent);
            pen.line(&[(8.5, 14.5), (15.5, 14.5)], pen.accent);
        }
        Icon::Open | Icon::Folder => {
            pen.folder();
            if matches!(icon, Icon::Open) {
                pen.arrow((12.0, 17.0), (12.0, 10.0), pen.accent);
            }
        }
        Icon::Save => pen.floppy(),
        Icon::SaveAs => {
            pen.floppy();
            pen.line(&[(14.0, 22.0), (22.0, 14.0)], pen.accent);
        }
        Icon::Import => {
            pen.tray();
            pen.arrow((12.0, 3.0), (12.0, 15.0), pen.accent);
        }
        Icon::Export => {
            pen.tray();
            pen.arrow((12.0, 16.0), (12.0, 3.5), pen.accent);
        }
        Icon::Report => {
            pen.page();
            for y in [12.0, 15.0, 18.0] {
                pen.line(&[(8.0, y), (16.0, y)], pen.accent);
            }
        }
        Icon::Image => {
            pen.block(3.0, 5.0, 21.0, 19.0);
            pen.closed(
                &[(5.0, 17.0), (10.0, 10.5), (14.0, 15.0)],
                pen.tint(),
                pen.accent,
            );
            pen.closed(
                &[(12.0, 17.0), (16.0, 12.0), (19.5, 17.0)],
                pen.tint(),
                pen.accent,
            );
            pen.circle(16.5, 8.5, 1.5, pen.accent_fill, Stroke::NONE);
        }
        Icon::Table => {
            pen.block(3.0, 5.0, 21.0, 19.0);
            pen.line(&[(3.0, 9.5), (21.0, 9.5)], pen.accent);
            pen.line(&[(3.0, 14.25), (21.0, 14.25)], pen.ink);
            pen.line(&[(9.0, 5.0), (9.0, 19.0)], pen.ink);
        }
        Icon::Library => {
            pen.block(4.0, 4.0, 8.5, 20.0);
            pen.block(9.5, 4.0, 14.0, 20.0);
            pen.line(
                &[
                    (15.5, 5.0),
                    (20.0, 4.0),
                    (21.0, 19.5),
                    (17.0, 20.5),
                    (15.5, 5.0),
                ],
                pen.accent,
            );
        }
        _ => {}
    }
}

/// Geometry: shapes and what is done to them.
fn draw_geometry(pen: &Pen, icon: Icon) {
    match icon {
        Icon::Rectangle => {
            pen.rect(4.0, 6.0, 20.0, 18.0, pen.tint(), pen.accent);
            for (x, y) in [(4.0, 6.0), (20.0, 6.0), (4.0, 18.0), (20.0, 18.0)] {
                pen.circle(x, y, 1.6, pen.ink_fill, Stroke::NONE);
            }
        }
        Icon::Outline => {
            let corners = [
                (4.0, 18.0),
                (6.0, 6.0),
                (13.0, 9.0),
                (20.0, 4.0),
                (19.0, 19.0),
            ];
            let mut closed = corners.to_vec();
            closed.push(corners[0]);
            pen.line(&closed, pen.accent);
            for (x, y) in corners {
                pen.circle(x, y, 1.6, pen.ink_fill, Stroke::NONE);
            }
        }
        Icon::Duplicate => {
            pen.block(3.0, 3.0, 15.0, 15.0);
            pen.rect(9.0, 9.0, 21.0, 21.0, pen.tint(), pen.accent);
        }
        Icon::Delete => {
            pen.line(&[(4.0, 6.5), (20.0, 6.5)], pen.ink);
            pen.line(&[(9.5, 6.5), (9.5, 3.5), (14.5, 3.5), (14.5, 6.5)], pen.ink);
            pen.line(
                &[(6.0, 6.5), (7.0, 20.5), (17.0, 20.5), (18.0, 6.5)],
                pen.ink,
            );
            pen.line(&[(10.0, 10.0), (10.0, 17.0)], pen.accent);
            pen.line(&[(14.0, 10.0), (14.0, 17.0)], pen.accent);
        }
        Icon::Origin => {
            pen.arrow((5.0, 19.0), (21.0, 19.0), pen.ink);
            pen.arrow((5.0, 19.0), (5.0, 3.0), pen.ink);
            pen.circle(5.0, 19.0, 2.5, pen.accent_fill, Stroke::NONE);
        }
        Icon::Clip => {
            pen.closed(
                &[(3.0, 3.0), (12.0, 3.0), (12.0, 21.0), (3.0, 21.0)],
                pen.tint(),
                Stroke::NONE,
            );
            pen.line(&[(12.0, 2.0), (12.0, 22.0)], pen.accent);
            pen.line(&[(14.5, 6.0), (20.5, 12.0), (14.5, 18.0)], pen.ink);
        }
        Icon::Fill => {
            pen.closed(
                &[
                    (4.0, 8.0),
                    (12.0, 3.0),
                    (20.0, 8.0),
                    (18.0, 20.0),
                    (6.0, 20.0),
                ],
                pen.tint(),
                pen.ink,
            );
            pen.circle(12.0, 12.5, 2.3, pen.accent_fill, Stroke::NONE);
        }
        Icon::Layers => {
            pen.closed(
                &[(12.0, 3.0), (21.0, 8.0), (12.0, 13.0), (3.0, 8.0)],
                pen.tint(),
                pen.accent,
            );
            pen.line(&[(3.0, 12.0), (12.0, 17.0), (21.0, 12.0)], pen.ink);
            pen.line(&[(3.0, 16.0), (12.0, 21.0), (21.0, 16.0)], pen.ink);
        }
        Icon::Body => pen.rect(4.0, 4.0, 20.0, 20.0, pen.tint(), pen.accent),
        Icon::Edge => {
            pen.block(4.0, 4.0, 20.0, 20.0);
            pen.line(
                &[(4.0, 4.0), (20.0, 4.0)],
                Stroke::new(pen.accent.width * 1.6, pen.accent.color),
            );
        }
        Icon::Probe => {
            pen.circle(12.0, 12.0, 7.0, Color32::TRANSPARENT, pen.ink);
            pen.line(&[(12.0, 2.0), (12.0, 8.0)], pen.ink);
            pen.line(&[(12.0, 16.0), (12.0, 22.0)], pen.ink);
            pen.line(&[(2.0, 12.0), (8.0, 12.0)], pen.ink);
            pen.line(&[(16.0, 12.0), (22.0, 12.0)], pen.ink);
            pen.circle(12.0, 12.0, 2.0, pen.accent_fill, Stroke::NONE);
        }
        _ => {}
    }
}

/// Physics: materials, boundaries, heat.
fn draw_physics(pen: &Pen, icon: Icon) {
    match icon {
        Icon::Material => {
            pen.block(4.0, 4.0, 20.0, 20.0);
            for k in [8.0, 13.0, 18.0, 23.0, 28.0] {
                let a = (k - 16.0_f32).max(0.0);
                let b = k.min(16.0);
                pen.line(&[(4.0 + a, 4.0 + b), (4.0 + b, 4.0 + a)], pen.accent);
            }
        }
        Icon::Boundary => {
            pen.block(5.0, 9.0, 19.0, 21.0);
            pen.line(&[(5.0, 9.0), (19.0, 9.0)], pen.accent);
            for x in [8.0, 12.0, 16.0] {
                pen.arrow((x, 8.0), (x, 2.5), pen.accent);
            }
        }
        Icon::Contact => {
            pen.block(3.0, 6.0, 11.0, 18.0);
            pen.block(13.0, 6.0, 21.0, 18.0);
            pen.line(&[(12.0, 3.0), (12.0, 21.0)], pen.accent);
        }
        Icon::Temperature => {
            pen.line(&[(10.0, 15.0), (10.0, 5.0)], pen.ink);
            pen.arc(12.0, 5.0, 2.0, std::f32::consts::PI, TAU, pen.ink);
            pen.line(&[(14.0, 5.0), (14.0, 15.0)], pen.ink);
            pen.circle(12.0, 18.0, 4.0, Color32::TRANSPARENT, pen.ink);
            pen.circle(12.0, 18.0, 2.4, pen.accent_fill, Stroke::NONE);
            pen.line(&[(12.0, 16.0), (12.0, 9.0)], pen.accent);
        }
        Icon::Convection => {
            for y in [7.0, 12.0, 17.0] {
                let points: Vec<(f32, f32)> = (0..=16)
                    .map(|i| {
                        let x = 3.0 + 18.0 * i as f32 / 16.0;
                        (x, y + 1.6 * (x * 0.7).sin())
                    })
                    .collect();
                pen.line(&points, if y == 12.0 { pen.accent } else { pen.ink });
            }
        }
        Icon::HeatFlux => {
            pen.line(&[(3.0, 21.0), (21.0, 21.0)], pen.ink);
            for x in [6.0, 12.0, 18.0] {
                pen.arrow((x, 18.5), (x, 4.0), pen.accent);
            }
        }
        Icon::Power => pen.closed(
            &[
                (13.0, 2.0),
                (5.0, 13.5),
                (11.0, 13.5),
                (10.0, 22.0),
                (19.0, 10.0),
                (13.0, 10.0),
            ],
            pen.tint(),
            pen.accent,
        ),
        Icon::Insulated => {
            pen.line(&[(6.0, 3.0), (6.0, 21.0)], pen.accent);
            for y in [5.0, 9.0, 13.0, 17.0] {
                pen.line(&[(6.0, y + 4.0), (2.5, y + 0.5)], pen.ink);
            }
            pen.arrow((19.0, 12.0), (9.5, 12.0), pen.ink);
            pen.line(&[(9.0, 8.5), (12.5, 15.5)], pen.accent);
        }
        Icon::Radiation => {
            pen.circle(12.0, 12.0, 4.0, pen.tint(), pen.accent);
            for i in 0..8 {
                let a = i as f32 * TAU / 8.0;
                pen.line(
                    &[
                        (12.0 + 6.5 * a.cos(), 12.0 + 6.5 * a.sin()),
                        (12.0 + 9.5 * a.cos(), 12.0 + 9.5 * a.sin()),
                    ],
                    pen.ink,
                );
            }
        }
        _ => {}
    }
}

/// Computing and results.
fn draw_computing(pen: &Pen, icon: Icon) {
    match icon {
        Icon::Mesh => {
            pen.block(3.0, 3.0, 21.0, 21.0);
            for v in [9.0, 15.0] {
                pen.line(&[(v, 3.0), (v, 21.0)], pen.ink);
                pen.line(&[(3.0, v), (21.0, v)], pen.ink);
            }
            pen.rect(9.0, 9.0, 15.0, 15.0, pen.tint(), pen.accent);
        }
        Icon::Solve | Icon::Play => pen.closed(
            &[(7.0, 4.0), (20.0, 12.0), (7.0, 20.0)],
            pen.accent_fill.gamma_multiply(0.8),
            pen.accent,
        ),
        Icon::Stop => pen.rect(
            6.0,
            6.0,
            18.0,
            18.0,
            pen.ink_fill.gamma_multiply(0.5),
            pen.ink,
        ),
        Icon::Pause => {
            pen.rect(6.0, 5.0, 10.0, 19.0, pen.tint(), pen.accent);
            pen.rect(14.0, 5.0, 18.0, 19.0, pen.tint(), pen.accent);
        }
        Icon::Field => {
            let bands = [0.25, 0.45, 0.65, 0.85];
            for (i, alpha) in bands.iter().enumerate() {
                let x0 = 3.0 + 4.5 * i as f32;
                pen.rect(
                    x0,
                    5.0,
                    x0 + 4.5,
                    19.0,
                    pen.accent_fill.gamma_multiply(*alpha),
                    Stroke::NONE,
                );
            }
            pen.block(3.0, 5.0, 21.0, 19.0);
        }
        Icon::Study => {
            pen.line(&[(3.0, 3.0), (3.0, 21.0), (21.0, 21.0)], pen.ink);
            for (x, y) in [
                (8.0, 16.0),
                (8.0, 10.0),
                (14.0, 16.0),
                (14.0, 10.0),
                (20.0, 16.0),
                (20.0, 10.0),
            ] {
                pen.circle(x, y, 1.7, pen.accent_fill, Stroke::NONE);
            }
        }
        Icon::Chart => {
            pen.line(&[(3.0, 3.0), (3.0, 21.0), (21.0, 21.0)], pen.ink);
            pen.line(
                &[(5.0, 17.0), (10.0, 11.0), (14.0, 14.0), (20.0, 5.0)],
                pen.accent,
            );
        }
        Icon::Clock => {
            pen.circle(12.0, 12.0, 9.0, Color32::TRANSPARENT, pen.ink);
            pen.line(&[(12.0, 6.0), (12.0, 12.0), (16.5, 14.5)], pen.accent);
        }
        _ => {}
    }
}

/// View and program.
fn draw_program(pen: &Pen, icon: Icon) {
    match icon {
        Icon::Fit => {
            for (x, y, dx, dy) in [
                (3.0, 3.0, 1.0, 1.0),
                (21.0, 3.0, -1.0, 1.0),
                (3.0, 21.0, 1.0, -1.0),
                (21.0, 21.0, -1.0, -1.0),
            ] {
                pen.line(&[(x + 6.0 * dx, y), (x, y), (x, y + 6.0 * dy)], pen.ink);
            }
            pen.rect(8.0, 9.0, 16.0, 15.0, pen.tint(), pen.accent);
        }
        Icon::Language => {
            pen.circle(12.0, 12.0, 9.0, Color32::TRANSPARENT, pen.ink);
            pen.line(&[(3.0, 12.0), (21.0, 12.0)], pen.ink);
            let meridian: Vec<(f32, f32)> = (0..=16)
                .map(|i| {
                    let a = -FRAC_PI_2 + std::f32::consts::PI * i as f32 / 16.0;
                    (12.0 + 4.0 * a.cos(), 12.0 + 9.0 * a.sin())
                })
                .collect();
            pen.line(&meridian, pen.accent);
            let mirrored: Vec<(f32, f32)> = meridian.iter().map(|&(x, y)| (24.0 - x, y)).collect();
            pen.line(&mirrored, pen.accent);
        }
        Icon::Theme => {
            pen.circle(12.0, 12.0, 8.5, Color32::TRANSPARENT, pen.ink);
            let half: Vec<(f32, f32)> = (0..=16)
                .map(|i| {
                    let a = -FRAC_PI_2 + std::f32::consts::PI * i as f32 / 16.0;
                    (12.0 + 8.5 * a.cos(), 12.0 + 8.5 * a.sin())
                })
                .collect();
            pen.closed(&half, pen.accent_fill.gamma_multiply(0.8), Stroke::NONE);
        }
        Icon::Zoom | Icon::Search => {
            pen.circle(10.0, 10.0, 6.5, Color32::TRANSPARENT, pen.ink);
            pen.line(&[(15.0, 15.0), (21.0, 21.0)], pen.accent);
            if matches!(icon, Icon::Zoom) {
                pen.line(&[(7.0, 10.0), (13.0, 10.0)], pen.ink);
                pen.line(&[(10.0, 7.0), (10.0, 13.0)], pen.ink);
            }
        }
        Icon::Info => {
            pen.circle(12.0, 12.0, 9.0, Color32::TRANSPARENT, pen.ink);
            pen.line(&[(12.0, 11.0), (12.0, 17.0)], pen.accent);
            pen.circle(12.0, 7.5, 1.3, pen.accent_fill, Stroke::NONE);
        }
        Icon::Settings => {
            pen.circle(12.0, 12.0, 3.0, Color32::TRANSPARENT, pen.accent);
            pen.circle(12.0, 12.0, 6.5, Color32::TRANSPARENT, pen.ink);
            for i in 0..8 {
                let a = i as f32 * TAU / 8.0;
                pen.line(
                    &[
                        (12.0 + 6.5 * a.cos(), 12.0 + 6.5 * a.sin()),
                        (12.0 + 9.0 * a.cos(), 12.0 + 9.0 * a.sin()),
                    ],
                    pen.ink,
                );
            }
        }
        Icon::Check => {
            pen.circle(12.0, 12.0, 9.0, Color32::TRANSPARENT, pen.ink);
            pen.line(&[(7.5, 12.5), (10.5, 15.5), (16.5, 8.5)], pen.accent);
        }
        Icon::Model => {
            pen.block(3.0, 3.0, 10.0, 9.0);
            pen.line(&[(6.5, 9.0), (6.5, 18.0), (13.0, 18.0)], pen.ink);
            pen.line(&[(6.5, 12.5), (13.0, 12.5)], pen.ink);
            pen.rect(13.0, 10.0, 20.0, 15.0, pen.tint(), pen.accent);
            pen.rect(13.0, 15.5, 20.0, 20.5, pen.tint(), pen.accent);
        }
        _ => {}
    }
}
