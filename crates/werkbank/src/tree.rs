//! The model tree: what the model consists of, as rows to select and open.
//!
//! The application builds the nodes each frame from its model — for the size
//! of model a desktop tool edits that is cheaper than keeping a second copy in
//! step with the first, and it cannot go stale. Which folders are open lives
//! in egui's memory under the tree's id.
//!
//! The tree only reports. A click, a double-click and a context menu come
//! back in [`TreeResponse`]; selecting, editing and deleting are the
//! application's, through its commands — the same ones the ribbon runs.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};

use egui::{pos2, vec2, Align, Color32, Id, Modifiers, Rect, Sense, Stroke, Ui};

use crate::icon::{self, Icon};
use crate::palette::Palette;

/// One row and what hangs below it.
#[derive(Clone, Debug)]
pub struct Node<K> {
    pub key: K,
    pub label: String,
    pub icon: Icon,
    /// A colour square in front of the label — a region's colour.
    pub swatch: Option<Color32>,
    /// Short weak text at the end of the row: a count, a value, a unit.
    pub detail: Option<String>,
    /// Drawn in the warning colour: something about it needs attention.
    pub warning: bool,
    /// Open until the user closes it.
    pub open: bool,
    pub children: Vec<Node<K>>,
}

impl<K> Node<K> {
    pub fn new(key: K, label: impl Into<String>, icon: Icon) -> Node<K> {
        Node {
            key,
            label: label.into(),
            icon,
            swatch: None,
            detail: None,
            warning: false,
            open: false,
            children: Vec::new(),
        }
    }

    pub fn swatch(mut self, colour: Color32) -> Self {
        self.swatch = Some(colour);
        self
    }

    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    pub fn warning(mut self, warning: bool) -> Self {
        self.warning = warning;
        self
    }

    pub fn open(mut self) -> Self {
        self.open = true;
        self
    }

    pub fn children(mut self, children: Vec<Node<K>>) -> Self {
        self.children = children;
        self
    }
}

/// What happened in the tree this frame.
#[derive(Clone, Debug)]
pub struct TreeResponse<K> {
    pub clicked: Option<K>,
    /// The modifiers held on the click: Ctrl/Cmd adds, Shift extends.
    pub modifiers: Modifiers,
    pub double_clicked: Option<K>,
    /// The row under the pointer, for highlighting it in the drawing.
    pub hovered: Option<K>,
}

#[derive(Clone, Default)]
struct Memory {
    /// Folders the user opened or closed, by hashed key. Absent: the node's
    /// own default.
    open: HashMap<u64, bool>,
    /// The selection last frame, to notice a selection made elsewhere.
    selected: Vec<u64>,
    /// Folders opened for a selection made elsewhere, not by the user. They
    /// close again when that selection moves on.
    revealed: Vec<u64>,
    /// The last click was in the tree: the rows must not move below it.
    clicked: bool,
}

impl Memory {
    fn reveal<K: Hash>(&mut self, nodes: &[Node<K>], selected: &[u64]) {
        let mut path = Vec::new();
        for node in nodes {
            path_to(node, selected, &mut path);
        }
        if std::mem::take(&mut self.clicked) {
            self.revealed.clear();
        }
        for key in std::mem::take(&mut self.revealed) {
            if path.iter().any(|p| p.0 == key) {
                self.revealed.push(key);
            } else {
                self.open.insert(key, false);
            }
        }
        for (key, default) in path {
            if !self.open.insert(key, true).unwrap_or(default) {
                self.revealed.push(key);
            }
        }
    }

    fn toggle(&mut self, key: u64, open: bool) {
        self.open.insert(key, open);
        self.revealed.retain(|&k| k != key);
    }
}

pub const ROW_HEIGHT: f32 = 22.0;
const INDENT: f32 = 14.0;
const ICON: f32 = 16.0;

pub struct Tree<'a, K> {
    id: Id,
    nodes: &'a [Node<K>],
    selected: &'a [K],
    palette: Option<Palette>,
    warning: Color32,
}

impl<'a, K: Clone + Hash + PartialEq> Tree<'a, K> {
    pub fn new(
        id_salt: impl Hash + std::fmt::Debug,
        nodes: &'a [Node<K>],
        selected: &'a [K],
    ) -> Tree<'a, K> {
        Tree {
            id: Id::unique(id_salt),
            nodes,
            selected,
            palette: None,
            warning: Color32::from_rgb(0xe0, 0x9b, 0x2d),
        }
    }

    pub fn palette(mut self, palette: Palette) -> Self {
        self.palette = Some(palette);
        self
    }

    pub fn warning_colour(mut self, colour: Color32) -> Self {
        self.warning = colour;
        self
    }

    /// Draw the rows. `menu` fills a row's context menu.
    pub fn show(self, ui: &mut Ui, mut menu: impl FnMut(&mut Ui, &K)) -> TreeResponse<K> {
        let palette = self
            .palette
            .unwrap_or_else(|| Palette::from_visuals(ui.visuals()));
        let mut memory: Memory = ui
            .ctx()
            .data(|data| data.get_temp(self.id))
            .unwrap_or_default();

        // A selection made elsewhere — in the drawing — opens the folders on
        // the way to it and scrolls it into view. A selection made here does
        // the same harmlessly.
        let selected: Vec<u64> = self.selected.iter().map(hash).collect();
        let reveal = selected != memory.selected && !selected.is_empty();
        if reveal {
            memory.reveal(self.nodes, &selected);
        }
        memory.selected = selected.clone();

        let mut out = TreeResponse {
            clicked: None,
            modifiers: Modifiers::NONE,
            double_clicked: None,
            hovered: None,
        };
        let mut rows = Rows {
            tree: &self,
            palette,
            memory: &mut memory,
            selected: &selected,
            reveal,
            out: &mut out,
            menu: &mut menu,
        };
        for node in self.nodes {
            rows.row(ui, node, 0);
        }
        memory.clicked |= out.clicked.is_some();
        ui.ctx().data_mut(|data| data.insert_temp(self.id, memory));
        out
    }
}

struct Rows<'t, 'a, K, M> {
    tree: &'t Tree<'a, K>,
    palette: Palette,
    memory: &'t mut Memory,
    selected: &'t [u64],
    reveal: bool,
    out: &'t mut TreeResponse<K>,
    menu: &'t mut M,
}

/// A row as it is this frame.
#[derive(Clone, Copy)]
struct RowState {
    key: u64,
    /// `None`: nothing below it to open.
    open: Option<bool>,
    selected: bool,
}

impl<K: Clone + Hash + PartialEq, M: FnMut(&mut Ui, &K)> Rows<'_, '_, K, M> {
    fn row(&mut self, ui: &mut Ui, node: &Node<K>, depth: usize) {
        let key = hash(&node.key);
        let open =
            (!node.children.is_empty()).then(|| *self.memory.open.get(&key).unwrap_or(&node.open));
        let state = RowState {
            key,
            open,
            selected: self.selected.contains(&key),
        };

        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), Sense::click());
        let left = rect.left() + 4.0 + depth as f32 * INDENT;
        let chevron =
            Rect::from_center_size(pos2(left + 6.0, rect.center().y), vec2(12.0, ROW_HEIGHT));
        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            background(
                painter,
                &self.palette,
                rect,
                state.selected,
                response.hovered(),
            );
            if let Some(open) = open {
                chevron_mark(painter, chevron.center(), open, self.palette.text_weak);
            }
            let x = marks(painter, &self.palette, node, left + 14.0, rect.center().y);
            self.texts(ui, node, rect, x);
        }

        if self.reveal && state.selected {
            response.scroll_to_me(Some(Align::Center));
        }
        let on_chevron = response
            .interact_pointer_pos()
            .is_some_and(|at| chevron.expand2(vec2(3.0, 0.0)).contains(at));
        self.react(ui, node, &response, state, on_chevron);
        response.context_menu(|ui| (self.menu)(ui, &node.key));

        if open == Some(true) {
            for child in &node.children {
                self.row(ui, child, depth + 1);
            }
        }
    }

    /// Label and detail from `x` on. The name has the room it needs; the
    /// detail gets what is left, and gives way first. A row whose name is
    /// cut to three letters so that a unit can be shown in full has its
    /// priorities upside down.
    fn texts(&self, ui: &Ui, node: &Node<K>, rect: Rect, x: f32) {
        let painter = ui.painter();
        let ink = if node.warning {
            self.tree.warning
        } else {
            self.palette.text
        };
        let font = egui::TextStyle::Body.resolve(ui.style());
        let right = rect.right() - 6.0;
        let label = painter.layout_no_wrap(node.label.clone(), font.clone(), ink);
        let room = right - (x + label.size().x).min(right) - 12.0;
        painter
            .with_clip_rect(Rect::from_min_max(
                pos2(x, rect.top()),
                pos2(right, rect.bottom()),
            ))
            .galley(pos2(x, rect.center().y - label.size().y / 2.0), label, ink);
        let Some(detail) = node.detail.as_ref().filter(|_| room > 16.0) else {
            return;
        };
        let weak = self.palette.text_weak;
        let galley =
            painter.layout_no_wrap(elide(painter, &font, detail, room), font.clone(), weak);
        painter.galley(
            pos2(
                right - galley.size().x,
                rect.center().y - galley.size().y / 2.0,
            ),
            galley,
            weak,
        );
    }

    /// What a click on the row means: open or close, select, activate.
    fn react(
        &mut self,
        ui: &Ui,
        node: &Node<K>,
        response: &egui::Response,
        state: RowState,
        on_chevron: bool,
    ) {
        if response.hovered() {
            self.out.hovered = Some(node.key.clone());
        }
        let toggled = state.open.map(|open| !open);
        match toggled {
            Some(open) if response.clicked() && on_chevron => {
                self.memory.toggle(state.key, open);
            }
            _ if response.double_clicked() => {
                if let Some(open) = toggled {
                    self.memory.toggle(state.key, open);
                }
                self.out.double_clicked = Some(node.key.clone());
            }
            _ if response.clicked() => {
                self.out.clicked = Some(node.key.clone());
                self.out.modifiers = ui.input(|input| input.modifiers);
            }
            _ => {}
        }
        // A context menu acts on the row it was opened on, so that row
        // becomes the selection — as in every file manager.
        if response.secondary_clicked() && !state.selected {
            self.out.clicked = Some(node.key.clone());
        }
    }
}

/// Selected rows carry a bar at the left edge, the hovered one a tint.
fn background(
    painter: &egui::Painter,
    palette: &Palette,
    rect: Rect,
    selected: bool,
    hovered: bool,
) {
    if selected {
        painter.rect_filled(rect, 0, palette.active);
        painter.rect_filled(
            Rect::from_min_size(rect.min, vec2(2.5, rect.height())),
            0,
            palette.accent,
        );
    } else if hovered {
        painter.rect_filled(rect, 0, palette.hover);
    }
}

/// The triangle in front of a row with children: down when open.
fn chevron_mark(painter: &egui::Painter, c: egui::Pos2, open: bool, colour: Color32) {
    let points = if open {
        vec![
            pos2(c.x - 3.5, c.y - 1.5),
            pos2(c.x, c.y + 2.0),
            pos2(c.x + 3.5, c.y - 1.5),
        ]
    } else {
        vec![
            pos2(c.x - 1.5, c.y - 3.5),
            pos2(c.x + 2.0, c.y),
            pos2(c.x - 1.5, c.y + 3.5),
        ]
    };
    painter.add(egui::Shape::line(points, Stroke::new(1.4, colour)));
}

/// Icon and colour square of a row, from `x` on. Returns where the label starts.
fn marks<K>(painter: &egui::Painter, palette: &Palette, node: &Node<K>, mut x: f32, y: f32) -> f32 {
    if !matches!(node.icon, Icon::None) {
        let at = Rect::from_center_size(pos2(x + ICON / 2.0, y), vec2(ICON, ICON));
        icon::paint(painter, at, node.icon, palette.text, palette.accent);
        x += ICON + 6.0;
    }
    if let Some(colour) = node.swatch {
        let at = Rect::from_center_size(pos2(x + 6.0, y), vec2(11.0, 11.0));
        painter.rect(
            at,
            2,
            colour,
            Stroke::new(1.0, palette.border),
            egui::StrokeKind::Inside,
        );
        x += 18.0;
    }
    x
}

/// `text`, shortened with an ellipsis until it fits into `width`.
fn elide(painter: &egui::Painter, font: &egui::FontId, text: &str, width: f32) -> String {
    let fits = |t: &str| {
        painter
            .layout_no_wrap(t.to_owned(), font.clone(), Color32::WHITE)
            .size()
            .x
            <= width
    };
    if fits(text) {
        return text.to_owned();
    }
    let mut chars: Vec<char> = text.chars().collect();
    while !chars.is_empty() {
        chars.pop();
        let candidate = format!("{}…", chars.iter().collect::<String>().trim_end());
        if fits(&candidate) {
            return candidate;
        }
    }
    String::new()
}

fn hash<K: Hash>(key: &K) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    key.hash(&mut hasher);
    hasher.finish()
}

/// Every folder that holds one of `selected`, with whether it is open by
/// default. Returns whether `node` or anything under it is selected.
fn path_to<K: Hash>(node: &Node<K>, selected: &[u64], path: &mut Vec<(u64, bool)>) -> bool {
    let mut below = false;
    for child in &node.children {
        below |= path_to(child, selected, path);
    }
    if below {
        path.push((hash(&node.key), node.open));
    }
    below || selected.contains(&hash(&node.key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_selection_opens_the_folders_above_it_and_only_those() {
        let tree = vec![
            Node::new("geometry", "Geometrie", Icon::Body).children(vec![
                Node::new("region:0", "A", Icon::Body),
                Node::new("region:1", "B", Icon::Body),
            ]),
            Node::new("boundaries", "Ränder", Icon::Boundary).children(vec![Node::new(
                "boundary:0",
                "oben",
                Icon::Boundary,
            )]),
        ];
        let (geometry, boundaries) = (hash(&"geometry"), hash(&"boundaries"));
        let mut m = Memory::default();
        m.reveal(&tree, &[hash(&"region:1")]);
        assert_eq!(
            (m.open.get(&geometry), m.open.get(&boundaries)),
            (Some(&true), None)
        );
        // the selection moves on: closed again
        m.reveal(&tree, &[hash(&"boundary:0")]);
        assert_eq!((m.open[&geometry], m.open[&boundaries]), (false, true));
        // but not what the user opened, nor after a click in the tree
        m.toggle(geometry, true);
        m.clicked = true;
        m.reveal(&tree, &[hash(&"region:0")]);
        assert_eq!((m.open[&geometry], m.open[&boundaries]), (true, true));
        m.reveal(&tree, &[hash(&"boundary:0")]);
        assert_eq!((m.open[&geometry], m.open[&boundaries]), (true, true));
    }
}
