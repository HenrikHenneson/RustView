//! The ribbon: tabs across the top, groups of commands below them.
//!
//! The layout is data — [`Tab`]s of [`Group`]s of [`Item`]s naming command
//! ids — so moving a command is an edit to a table, not to drawing code, and
//! the table reads as the program's map of what it can do.
//!
//! # When the window is too narrow
//!
//! [`fit`] decides, from the width alone, what is shown: buttons first
//! narrow, then groups hand their last buttons to their drop-down one at a
//! time, then the last groups move into the » menu. Nothing is ever dropped,
//! and because the answer depends on nothing but the width, it cannot
//! flicker between two frames. The rule is SolidCraft's (MIT OR Apache-2.0),
//! extended by a group caption that the group may not be narrower than.

use egui::{
    pos2, vec2, Align, Align2, Color32, FontId, Id, Layout, Rect, Sense, Stroke, Ui, UiBuilder,
};

use crate::command::{menu_item, Command, Host, State};
use crate::icon;
use crate::palette::Palette;

/// One tab of the ribbon.
#[derive(Clone, Copy, Debug)]
pub struct Tab {
    pub id: &'static str,
    pub label: &'static str,
    pub groups: &'static [Group],
}

/// A captioned group of commands on a tab.
#[derive(Clone, Copy, Debug)]
pub struct Group {
    pub label: &'static str,
    pub items: &'static [Item],
}

#[derive(Clone, Copy, Debug)]
pub enum Item {
    /// A tall button: icon above, label below.
    Large(&'static str),
    /// Up to three small buttons stacked in one column, for the commands one
    /// wants at hand but not in the way.
    Stack(&'static [&'static str]),
}

impl Group {
    /// Every command of the group, in reading order.
    pub fn commands(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.items.iter().flat_map(|item| match item {
            Item::Large(id) => std::slice::from_ref(id).iter().copied(),
            Item::Stack(ids) => ids.iter().copied(),
        })
    }
}

/// What happened in the ribbon this frame.
#[derive(Clone, Copy, Debug)]
pub struct RibbonResponse {
    /// The command to run.
    pub clicked: Option<&'static str>,
    /// The tab that is open.
    pub tab: &'static str,
    pub rect: Rect,
}

#[derive(Clone, Copy, Default)]
struct Memory {
    tab: Option<&'static str>,
    folded: bool,
}

pub const TAB_ROW_HEIGHT: f32 = 28.0;
pub const BODY_HEIGHT: f32 = 88.0;
const CAPTION_HEIGHT: f32 = 18.0;
const LARGE_ICON: f32 = 26.0;
const SMALL_ICON: f32 = 16.0;
const SMALL_ROW: f32 = 22.0;

/// The ribbon widget. Build it each frame from the static layout.
pub struct Ribbon<'a> {
    id: Id,
    tabs: &'a [Tab],
    palette: Option<Palette>,
    contextual: &'a [&'static str],
    hidden: &'a [&'static str],
    trailing: &'a [&'static str],
    leading: f32,
}

impl<'a> Ribbon<'a> {
    pub fn new(id_salt: impl std::hash::Hash + std::fmt::Debug, tabs: &'a [Tab]) -> Ribbon<'a> {
        Ribbon {
            id: Id::unique(id_salt),
            tabs,
            palette: None,
            contextual: &[],
            hidden: &[],
            trailing: &[],
            leading: 0.0,
        }
    }

    /// Free space before the first tab, for window buttons drawn over it.
    pub fn leading(mut self, width: f32) -> Self {
        self.leading = width;
        self
    }

    pub fn palette(mut self, palette: Palette) -> Self {
        self.palette = Some(palette);
        self
    }

    /// Tabs that belong to a mode the program is in — drawn in the accent
    /// colour, so it is visible that they will go away again.
    pub fn contextual(mut self, tabs: &'a [&'static str]) -> Self {
        self.contextual = tabs;
        self
    }

    /// Commands that stay at the right end of the ribbon on every tab —
    /// what belongs to the program rather than to a task (about, quit).
    /// They keep their place and size; the groups share what is left.
    pub fn trailing(mut self, commands: &'a [&'static str]) -> Self {
        self.trailing = commands;
        self
    }

    /// Tabs not shown at all right now.
    pub fn hidden(mut self, tabs: &'a [&'static str]) -> Self {
        self.hidden = tabs;
        self
    }

    /// Open a tab from code — when a tool is started from somewhere else, the
    /// ribbon should show the commands that go with it.
    pub fn select(
        ctx: &egui::Context,
        id_salt: impl std::hash::Hash + std::fmt::Debug,
        tab: &'static str,
    ) {
        let id = Id::unique(id_salt);
        ctx.data_mut(|data| {
            let memory = data.get_temp_mut_or_default::<Memory>(id);
            memory.tab = Some(tab);
        });
    }

    /// Draw the ribbon at the top of `ui`. `right` fills the free end of the
    /// tab row (search field, language, …), laid out right to left.
    pub fn show(self, ui: &mut Ui, host: &Host, right: impl FnOnce(&mut Ui)) -> RibbonResponse {
        let palette = self
            .palette
            .unwrap_or_else(|| Palette::from_visuals(ui.visuals()));
        let mut memory: Memory = ui
            .ctx()
            .data(|data| data.get_temp(self.id))
            .unwrap_or_default();
        let tabs: Vec<&Tab> = self
            .tabs
            .iter()
            .filter(|tab| !self.hidden.contains(&tab.id))
            .collect();
        let Some(first) = tabs.first() else {
            let rect = ui
                .allocate_exact_size(vec2(ui.available_width(), 0.0), Sense::hover())
                .0;
            return RibbonResponse {
                clicked: None,
                tab: "",
                rect,
            };
        };
        let current = memory
            .tab
            .and_then(|id| tabs.iter().find(|tab| tab.id == id))
            .copied()
            .unwrap_or(first);

        let height = TAB_ROW_HEIGHT + if memory.folded { 0.0 } else { BODY_HEIGHT };
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        let row = Rect::from_min_size(rect.min, vec2(rect.width(), TAB_ROW_HEIGHT));
        let body = Rect::from_min_max(pos2(rect.left(), row.bottom()), rect.max);
        let painter = ui.painter_at(rect);
        painter.rect_filled(row, 0, palette.panel);
        if !memory.folded {
            painter.rect_filled(body, 0, palette.bar);
        }
        painter.line_segment(
            [rect.left_bottom(), rect.right_bottom()],
            Stroke::new(1.0, palette.border),
        );

        // Tabs.
        let font = egui::TextStyle::Button.resolve(ui.style());
        let mut x = row.left() + 6.0 + self.leading;
        let mut chosen = current;
        for tab in &tabs {
            let selected = tab.id == current.id;
            let contextual = self.contextual.contains(&tab.id);
            let colour = if contextual {
                palette.accent
            } else if selected {
                palette.text
            } else {
                palette.text_weak
            };
            let galley =
                painter.layout_no_wrap((host.text)(tab.label).to_string(), font.clone(), colour);
            let tab_rect = Rect::from_min_size(
                pos2(x, row.top()),
                vec2(galley.size().x + 22.0, TAB_ROW_HEIGHT),
            );
            let response = ui.interact(tab_rect, self.id.with(("tab", tab.id)), Sense::click());
            if contextual {
                painter.rect_filled(
                    tab_rect.shrink2(vec2(1.0, 3.0)),
                    3,
                    palette.accent.gamma_multiply(0.12),
                );
            }
            if response.hovered() && !selected {
                painter.rect_filled(tab_rect.shrink2(vec2(1.0, 3.0)), 3, palette.hover);
            }
            let at = tab_rect.center() - galley.size() / 2.0;
            painter.galley(at, galley, colour);
            if selected && !memory.folded {
                let line = Rect::from_min_max(
                    pos2(tab_rect.left() + 6.0, tab_rect.bottom() - 2.5),
                    pos2(tab_rect.right() - 6.0, tab_rect.bottom()),
                );
                painter.rect_filled(line, 1, palette.accent);
            }
            if response.double_clicked() {
                memory.folded = !memory.folded;
            } else if response.clicked() {
                if selected {
                    memory.folded = false;
                }
                chosen = tab;
            }
            x = tab_rect.right() + 2.0;
        }
        memory.tab = Some(chosen.id);

        let right_rect = Rect::from_min_max(
            pos2(x + 16.0, row.top() + 2.0),
            pos2(row.right() - 6.0, row.bottom() - 2.0),
        );
        if right_rect.width() > 10.0 {
            ui.scope_builder(
                UiBuilder::new()
                    .max_rect(right_rect)
                    .layout(Layout::right_to_left(Align::Center)),
                right,
            );
        }

        let mut clicked = None;
        if !memory.folded {
            clicked = self.groups(ui, host, &palette, chosen, body);
        }
        ui.ctx().data_mut(|data| data.insert_temp(self.id, memory));
        RibbonResponse {
            clicked,
            tab: chosen.id,
            rect,
        }
    }

    /// The command area of a tab: its groups from the left, as many as fit,
    /// the rest in the » menu; the trailing commands at the right end.
    fn groups(
        &self,
        ui: &mut Ui,
        host: &Host,
        palette: &Palette,
        tab: &Tab,
        body: Rect,
    ) -> Option<&'static str> {
        let painter = ui.painter_at(body);
        let (font, caption_font) = (
            egui::TextStyle::Button.resolve(ui.style()),
            egui::TextStyle::Small.resolve(ui.style()),
        );
        let look = Look {
            host,
            palette,
            font: &font,
            caption_font: &caption_font,
        };

        let trailing: Vec<f32> = self
            .trailing
            .iter()
            .map(|id| large_width(&painter, &font, ribbon_label_of(host, id)))
            .collect();
        let trailing_room = trailing_room(&trailing);
        let plans = fit(
            &panel_sizes(&painter, &look, tab),
            body.width() - 8.0 - trailing_room,
        );

        let mut clicked = self.trailing_buttons(ui, &look, body, &trailing);
        let mut x = body.left() + 4.0;
        let mut overflow: Vec<&Group> = Vec::new();
        for (index, (group, plan)) in tab.groups.iter().zip(&plans).enumerate() {
            if plan.fit == Fit::More {
                overflow.push(group);
                continue;
            }
            let hit = group_panel(
                ui,
                &look,
                body,
                x,
                group,
                plan,
                self.id.with((tab.id, index)),
            );
            clicked = clicked.or(hit);
            x += plan.width();
            separator(&painter, palette, body, x);
            x += PANEL_GAP;
        }
        if !overflow.is_empty() {
            let more = Rect::from_min_size(
                pos2(body.right() - trailing_room - MORE_ROOM, buttons_top(body)),
                vec2(MORE_ROOM - 4.0, BUTTONS_HEIGHT),
            );
            clicked = clicked.or(more_menu(
                ui,
                &look,
                more,
                &overflow,
                self.id.with((tab.id, "more")),
            ));
        }
        clicked
    }

    /// The commands that stay at the right end on every tab.
    fn trailing_buttons(
        &self,
        ui: &mut Ui,
        look: &Look,
        body: Rect,
        widths: &[f32],
    ) -> Option<&'static str> {
        if widths.is_empty() {
            return None;
        }
        let start = body.right() - trailing_room(widths);
        separator(&ui.painter_at(body), look.palette, body, start);
        let mut clicked = None;
        let mut x = start + PANEL_GAP;
        for (k, (cmd, width)) in self.trailing.iter().zip(widths).enumerate() {
            let cell =
                Rect::from_min_size(pos2(x, buttons_top(body)), vec2(*width, BUTTONS_HEIGHT));
            clicked = clicked.or(large_button(
                ui,
                look,
                cell,
                cmd,
                self.id.with(("trailing", k)),
            ));
            x += width + BUTTON_GAP;
        }
        clicked
    }
}

/// What every part of the ribbon is drawn with.
#[derive(Clone, Copy)]
struct Look<'a> {
    host: &'a Host<'a>,
    palette: &'a Palette,
    font: &'a FontId,
    caption_font: &'a FontId,
}

/// Height of the buttons: the body without the caption row.
const BUTTONS_HEIGHT: f32 = BODY_HEIGHT - CAPTION_HEIGHT - 6.0;

fn buttons_top(body: Rect) -> f32 {
    body.top() + 3.0
}

/// The room the trailing commands take, with their separator.
fn trailing_room(widths: &[f32]) -> f32 {
    if widths.is_empty() {
        return 0.0;
    }
    widths.iter().sum::<f32>() + (widths.len() - 1) as f32 * BUTTON_GAP + PANEL_GAP + 4.0
}

/// The vertical line after a group, in the middle of the gap that starts at `x`.
fn separator(painter: &egui::Painter, palette: &Palette, body: Rect, x: f32) {
    let x = x + PANEL_GAP / 2.0;
    painter.line_segment(
        [pos2(x, body.top() + 6.0), pos2(x, body.bottom() - 6.0)],
        Stroke::new(1.0, palette.border),
    );
}

/// What [`fit`] needs to know of each group of a tab.
fn panel_sizes(painter: &egui::Painter, look: &Look, tab: &Tab) -> Vec<PanelSize> {
    let button = |item: &Item| match item {
        Item::Large(id) => ButtonSize {
            width: large_width(painter, look.font, ribbon_label_of(look.host, id)),
            min_width: BUTTON_MIN_WIDTH,
        },
        Item::Stack(ids) => {
            let width = stack_width(painter, look.font, look.host, ids);
            ButtonSize {
                width,
                min_width: width,
            }
        }
    };
    let caption = |group: &Group| {
        text_width(painter, look.caption_font, (look.host.text)(group.label)) + 16.0
    };
    tab.groups
        .iter()
        .map(|group| PanelSize {
            buttons: group.items.iter().map(button).collect(),
            caption: caption(group),
        })
        .collect()
}

/// The commands as rows of a menu. Returns the one that was clicked.
fn command_menu(
    ui: &mut Ui,
    host: &Host,
    commands: impl Iterator<Item = &'static str>,
) -> Option<&'static str> {
    let mut clicked = None;
    for cmd in commands {
        if menu_item(ui, host, cmd) {
            clicked = Some(cmd);
        }
    }
    clicked
}

/// One group at `x`: its buttons (or the one button it has collapsed to)
/// and its caption.
fn group_panel(
    ui: &mut Ui,
    look: &Look,
    body: Rect,
    x: f32,
    group: &Group,
    plan: &Plan,
    id: Id,
) -> Option<&'static str> {
    let width = plan.width();
    let area = Rect::from_min_size(pos2(x, buttons_top(body)), vec2(width, BUTTONS_HEIGHT));
    let from_buttons = match plan.fit {
        Fit::Buttons => group_buttons(ui, look, area, group, plan, id),
        Fit::Collapsed => collapsed_group(ui, look, area, group, id),
        Fit::More => None,
    };
    // A group that hides some of its buttons opens all of them from its caption.
    let hidden = plan.fit == Fit::Buttons && plan.shown < group.items.len();
    let caption_rect = Rect::from_min_size(
        pos2(x, body.bottom() - CAPTION_HEIGHT - 2.0),
        vec2(width, CAPTION_HEIGHT),
    );
    from_buttons.or(caption(ui, look, caption_rect, group, hidden, id))
}

/// The first `plan.shown` items of a group, centred in `area`.
fn group_buttons(
    ui: &mut Ui,
    look: &Look,
    area: Rect,
    group: &Group,
    plan: &Plan,
    id: Id,
) -> Option<&'static str> {
    let total: f32 = plan.widths.iter().take(plan.shown).sum::<f32>()
        + plan.shown.saturating_sub(1) as f32 * BUTTON_GAP;
    let mut x = area.left() + (area.width() - total) / 2.0;
    let mut clicked = None;
    for (k, item) in group.items.iter().take(plan.shown).enumerate() {
        let cell = Rect::from_min_size(pos2(x, area.top()), vec2(plan.widths[k], area.height()));
        let hit = match item {
            Item::Large(cmd) => large_button(ui, look, cell, cmd, id.with(k)),
            Item::Stack(cmds) => stack(ui, look, cell, cmds, id.with(k)),
        };
        clicked = clicked.or(hit);
        x += plan.widths[k] + BUTTON_GAP;
    }
    clicked
}

/// A whole group as one button that opens its commands.
fn collapsed_group(
    ui: &mut Ui,
    look: &Look,
    area: Rect,
    group: &Group,
    id: Id,
) -> Option<&'static str> {
    let first = group
        .commands()
        .next()
        .and_then(|cmd| look.host.command(cmd));
    let response = collapsed_button(ui, look, area, first, (look.host.text)(group.label), id);
    let mut clicked = None;
    egui::Popup::menu(&response).show(|ui| clicked = command_menu(ui, look.host, group.commands()));
    clicked
}

/// The caption below a group; with `hidden` commands it is a button for all of them.
fn caption(
    ui: &mut Ui,
    look: &Look,
    rect: Rect,
    group: &Group,
    hidden: bool,
    id: Id,
) -> Option<&'static str> {
    let name = (look.host.text)(group.label);
    let label = if hidden {
        format!("{name} ▾")
    } else {
        name.to_string()
    };
    let response = ui.interact(
        rect,
        id.with("caption"),
        if hidden {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let painter = ui.painter();
    if hidden && response.hovered() {
        painter.rect_filled(rect.shrink(1.0), 3, look.palette.hover);
    }
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        look.caption_font.clone(),
        look.palette.text_weak,
    );
    if !hidden {
        return None;
    }
    let mut clicked = None;
    egui::Popup::menu(&response).show(|ui| clicked = command_menu(ui, look.host, group.commands()));
    clicked
}

/// The » button: the groups that did not fit, as one menu.
fn more_menu(
    ui: &mut Ui,
    look: &Look,
    rect: Rect,
    groups: &[&Group],
    id: Id,
) -> Option<&'static str> {
    let response = ui.interact(rect, id, Sense::click());
    let painter = ui.painter();
    if response.hovered() {
        painter.rect_filled(rect, 4, look.palette.hover);
    }
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        "»",
        FontId::proportional(20.0),
        look.palette.text,
    );
    let mut clicked = None;
    egui::Popup::menu(&response).show(|ui| {
        for group in groups {
            ui.label(
                egui::RichText::new((look.host.text)(group.label))
                    .small()
                    .weak(),
            );
            clicked = command_menu(ui, look.host, group.commands()).or(clicked);
            ui.separator();
        }
    });
    clicked
}

/// The label of a tall button: the short one if the command has one.
fn ribbon_label_of(host: &Host, id: &str) -> &'static str {
    host.command(id).map_or("?", |command| {
        (host.text)(command.ribbon.unwrap_or(command.label))
    })
}

fn command_and_state(host: &Host, id: &str) -> Option<(&'static Command, State)> {
    let command = host.command(id);
    debug_assert!(
        command.is_some(),
        "the ribbon names an unknown command: {id}"
    );
    Some((command?, (host.state)(id)))
}

/// A tall button. Returns the command id when clicked.
fn large_button(
    ui: &mut Ui,
    look: &Look,
    rect: Rect,
    id: &'static str,
    widget: Id,
) -> Option<&'static str> {
    let Look {
        host,
        palette,
        font,
        ..
    } = *look;
    let (command, state) = command_and_state(host, id)?;
    let enabled = state.is_enabled();
    let response = ui.interact(
        rect,
        widget,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let painter = ui.painter();
    if state.active {
        painter.rect(
            rect,
            4,
            palette.active,
            Stroke::new(1.0, palette.accent.gamma_multiply(0.6)),
            egui::StrokeKind::Inside,
        );
    } else if response.is_pointer_button_down_on() && enabled {
        painter.rect_filled(rect, 4, palette.active);
    } else if response.hovered() && enabled {
        painter.rect_filled(rect, 4, palette.hover);
    }
    let icon_rect = Rect::from_center_size(
        pos2(rect.center().x, rect.top() + 6.0 + LARGE_ICON / 2.0),
        vec2(LARGE_ICON, LARGE_ICON),
    );
    icon::paint(
        painter,
        icon_rect,
        command.icon,
        palette.ink(enabled),
        palette.accent,
    );
    let lines = label_lines(painter, font, ribbon_label_of(host, id), rect.width() - 6.0);
    let mut job = egui::text::LayoutJob::simple(
        lines.join("\n"),
        font.clone(),
        palette.ink(enabled),
        f32::INFINITY,
    );
    job.halign = Align::Center;
    let galley = painter.layout_job(job);
    painter.galley(
        pos2(rect.center().x, icon_rect.bottom() + 4.0),
        galley,
        palette.text,
    );
    let response = response.on_hover_ui(|ui| host.tooltip(ui, command, &state));
    response.clicked().then_some(id)
}

/// A column of small buttons.
fn stack(
    ui: &mut Ui,
    look: &Look,
    rect: Rect,
    ids: &'static [&'static str],
    widget: Id,
) -> Option<&'static str> {
    let Look {
        host,
        palette,
        font,
        ..
    } = *look;
    let mut clicked = None;
    let rows = ids.len().max(1) as f32;
    let gap = ((rect.height() - rows * SMALL_ROW) / (rows + 1.0)).max(0.0);
    for (k, id) in ids.iter().enumerate() {
        let Some((command, state)) = command_and_state(host, id) else {
            continue;
        };
        let enabled = state.is_enabled();
        let row = Rect::from_min_size(
            pos2(rect.left(), rect.top() + gap + k as f32 * (SMALL_ROW + gap)),
            vec2(rect.width(), SMALL_ROW),
        );
        let response = ui.interact(
            row,
            widget.with(k),
            if enabled {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        let painter = ui.painter();
        if state.active {
            painter.rect_filled(row, 3, palette.active);
        } else if response.hovered() && enabled {
            painter.rect_filled(row, 3, palette.hover);
        }
        let icon_rect = Rect::from_center_size(
            pos2(row.left() + 4.0 + SMALL_ICON / 2.0, row.center().y),
            vec2(SMALL_ICON, SMALL_ICON),
        );
        icon::paint(
            painter,
            icon_rect,
            command.icon,
            palette.ink(enabled),
            palette.accent,
        );
        painter.text(
            pos2(icon_rect.right() + 6.0, row.center().y),
            Align2::LEFT_CENTER,
            ribbon_label_of(host, id),
            font.clone(),
            palette.ink(enabled),
        );
        let response = response.on_hover_ui(|ui| host.tooltip(ui, command, &state));
        if response.clicked() {
            clicked = Some(*id);
        }
    }
    clicked
}

/// A whole group folded into one button that opens its commands.
fn collapsed_button(
    ui: &mut Ui,
    look: &Look,
    rect: Rect,
    first: Option<&Command>,
    label: &str,
    id: Id,
) -> egui::Response {
    let Look { palette, font, .. } = *look;
    let response = ui.interact(rect, id.with("collapsed"), Sense::click());
    let painter = ui.painter();
    if response.hovered() {
        painter.rect_filled(rect, 4, palette.hover);
    }
    let icon_rect = Rect::from_center_size(
        pos2(rect.center().x, rect.top() + 6.0 + LARGE_ICON / 2.0),
        vec2(LARGE_ICON, LARGE_ICON),
    );
    if let Some(command) = first {
        icon::paint(
            painter,
            icon_rect,
            command.icon,
            palette.text,
            palette.accent,
        );
    }
    let lines = label_lines(painter, font, label, rect.width() - 14.0);
    let mut job = egui::text::LayoutJob::simple(
        format!("{} ▾", lines.join("\n")),
        font.clone(),
        palette.text,
        f32::INFINITY,
    );
    job.halign = Align::Center;
    painter.galley(
        pos2(rect.center().x, icon_rect.bottom() + 4.0),
        painter.layout_job(job),
        palette.text,
    );
    response
}

// ---------------------------------------------------------------------------
// Labels: at most two lines, broken at spaces, truncated with an ellipsis
// rather than ever split inside a word (after SolidCraft).

fn text_width(painter: &egui::Painter, font: &FontId, text: &str) -> f32 {
    painter
        .layout_no_wrap(text.to_owned(), font.clone(), Color32::WHITE)
        .size()
        .x
}

fn label_lines(painter: &egui::Painter, font: &FontId, label: &str, width: f32) -> Vec<String> {
    let normalized = label.split_whitespace().collect::<Vec<_>>().join(" ");
    let label = normalized.as_str();
    let mut end = 0;
    for token in label.split_inclusive(|c: char| c.is_whitespace() || c == '/' || c == '-') {
        let next = end + token.len();
        if end > 0 && text_width(painter, font, label[..next].trim()) > width {
            break;
        }
        end = next;
    }
    let (first, rest) = label.split_at(end);
    let mut lines = vec![first.trim().to_owned()];
    if !rest.trim().is_empty() {
        lines.push(rest.trim().to_owned());
    }
    for line in &mut lines {
        if text_width(painter, font, line) > width {
            while !line.is_empty() {
                line.pop();
                if text_width(painter, font, &format!("{}…", line.trim_end())) <= width {
                    break;
                }
            }
            *line = format!("{}…", line.trim_end());
        }
    }
    lines
}

fn large_width(painter: &egui::Painter, font: &FontId, label: &str) -> f32 {
    let widest = label_lines(painter, font, label, BUTTON_MAX_WIDTH - LABEL_PADDING)
        .iter()
        .map(|line| text_width(painter, font, line))
        .fold(0.0_f32, f32::max);
    (widest + LABEL_PADDING).clamp(BUTTON_MIN_WIDTH, BUTTON_MAX_WIDTH)
}

fn stack_width(painter: &egui::Painter, font: &FontId, host: &Host, ids: &[&str]) -> f32 {
    let widest = ids
        .iter()
        .map(|id| text_width(painter, font, ribbon_label_of(host, id)))
        .fold(0.0_f32, f32::max);
    4.0 + SMALL_ICON + 6.0 + widest + 8.0
}

// ---------------------------------------------------------------------------
// Fitting (after SolidCraft's `toolbar::fit`).

/// How a group is drawn on a ribbon that may be too narrow for every button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    /// Its first `shown` items; the caption opens the rest.
    Buttons,
    /// One button that opens the whole group.
    Collapsed,
    /// In the » menu at the end of the ribbon.
    More,
}

/// An item's preferred and smallest width. A stack keeps its width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonSize {
    pub width: f32,
    pub min_width: f32,
}

/// One group as [`fit`] sees it.
#[derive(Clone, Debug, PartialEq)]
pub struct PanelSize {
    pub buttons: Vec<ButtonSize>,
    /// The group is never narrower than its caption.
    pub caption: f32,
}

/// Where [`fit`] put a group.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub fit: Fit,
    pub shown: usize,
    pub widths: Vec<f32>,
    caption: f32,
}

impl Plan {
    fn full(panel: &PanelSize) -> Plan {
        Plan {
            fit: Fit::Buttons,
            shown: panel.buttons.len(),
            widths: panel.buttons.iter().map(|b| b.width).collect(),
            caption: panel.caption,
        }
    }

    fn more() -> Plan {
        Plan {
            fit: Fit::More,
            shown: 0,
            widths: Vec::new(),
            caption: 0.0,
        }
    }

    /// The group's width on the ribbon (0 in the » menu).
    pub fn width(&self) -> f32 {
        match self.fit {
            Fit::More => 0.0,
            Fit::Collapsed => COLLAPSED_WIDTH,
            Fit::Buttons => {
                panel_width(self.widths.get(..self.shown).unwrap_or_default()).max(self.caption)
            }
        }
    }
}

pub const BUTTON_GAP: f32 = 2.0;
pub const BUTTON_MIN_WIDTH: f32 = 50.0;
pub const BUTTON_MAX_WIDTH: f32 = 88.0;
const LABEL_PADDING: f32 = 10.0;
pub const COLLAPSED_WIDTH: f32 = 70.0;
/// The separator after each group.
const PANEL_GAP: f32 = 7.0;
/// The » button's room, taken only while some group is in it.
pub const MORE_ROOM: f32 = 36.0;

/// A group's width with these button widths.
pub fn panel_width(buttons: &[f32]) -> f32 {
    (buttons.iter().sum::<f32>() + buttons.len().saturating_sub(1) as f32 * BUTTON_GAP + 8.0)
        .max(COLLAPSED_WIDTH)
}

/// Fit groups into `room`, giving up as little as it takes:
/// 1. buttons narrow from their measured width to their minimum, together;
/// 2. groups hand their last items to the caption's drop-down one at a time,
///    the group showing the most first (the rightmost of equals), down to one
///    item, and a group with one left collapses into a single button;
/// 3. the last groups go into the » menu.
///
/// The result depends only on `room`, so it never flickers. Nothing is
/// dropped: every command stays reachable from a drop-down or the » menu.
pub fn fit(panels: &[PanelSize], room: f32) -> Vec<Plan> {
    let room = if room.is_finite() { room } else { 0.0 };
    if let Some(plans) = shrink(panels, room) {
        return plans;
    }
    for kept in (0..panels.len()).rev() {
        if let Some(mut plans) = shrink(&panels[..kept], room - MORE_ROOM) {
            plans.extend(panels.iter().skip(kept).map(|_| Plan::more()));
            return plans;
        }
    }
    panels.iter().map(|_| Plan::more()).collect()
}

fn used(plans: &[Plan]) -> f32 {
    plans
        .iter()
        .filter(|p| p.fit != Fit::More)
        .map(|p| p.width() + PANEL_GAP)
        .sum::<f32>()
        + 8.0
}

fn shrink(panels: &[PanelSize], room: f32) -> Option<Vec<Plan>> {
    let mut plans: Vec<Plan> = panels.iter().map(Plan::full).collect();
    if used(&plans) <= room {
        return Some(plans);
    }
    for reduction in 1..=((BUTTON_MAX_WIDTH - BUTTON_MIN_WIDTH) as usize) {
        for (plan, panel) in plans.iter_mut().zip(panels) {
            for (width, button) in plan.widths.iter_mut().zip(&panel.buttons) {
                *width = (button.width - reduction as f32).max(button.min_width);
            }
        }
        if used(&plans) <= room {
            return Some(plans);
        }
    }
    while used(&plans) > room {
        let (i, _) = plans
            .iter()
            .enumerate()
            .filter(|(_, p)| p.fit == Fit::Buttons && (p.shown > 1 || p.width() > COLLAPSED_WIDTH))
            .max_by(|(i, a), (j, b)| a.shown.cmp(&b.shown).then(i.cmp(j)))?;
        let plan = &mut plans[i];
        plan.shown = plan.shown.saturating_sub(1).max(1);
        if plan.shown == 1 {
            plan.fit = Fit::Collapsed;
        }
    }
    Some(plans)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn panel(widths: &[f32]) -> PanelSize {
        PanelSize {
            buttons: widths
                .iter()
                .map(|&width| ButtonSize {
                    width,
                    min_width: BUTTON_MIN_WIDTH,
                })
                .collect(),
            caption: 40.0,
        }
    }

    fn total(plans: &[Plan]) -> f32 {
        used(plans)
            + if plans.iter().any(|p| p.fit == Fit::More) {
                MORE_ROOM
            } else {
                0.0
            }
    }

    #[test]
    fn everything_fits_in_a_wide_window() {
        let panels = [panel(&[70.0, 70.0]), panel(&[60.0])];
        let plans = fit(&panels, 2000.0);
        assert!(plans.iter().all(|p| p.fit == Fit::Buttons));
        assert_eq!(plans[0].widths, vec![70.0, 70.0]);
    }

    #[test]
    fn buttons_narrow_before_anything_is_hidden() {
        let panels = [panel(&[80.0, 80.0, 80.0])];
        let wide = used(&fit(&panels, 2000.0));
        let plans = fit(&panels, wide - 20.0);
        assert_eq!(plans[0].fit, Fit::Buttons);
        assert_eq!(plans[0].shown, 3);
        assert!(plans[0].widths.iter().all(|&w| w < 80.0));
    }

    #[test]
    fn the_result_always_fits_and_nothing_is_lost() {
        let panels = [
            panel(&[80.0, 80.0, 80.0, 80.0]),
            panel(&[70.0, 70.0]),
            panel(&[60.0]),
            panel(&[75.0, 75.0, 75.0]),
        ];
        for room in (40..1400).step_by(7) {
            let room = room as f32;
            let plans = fit(&panels, room);
            assert_eq!(plans.len(), panels.len());
            let all_more = plans.iter().all(|p| p.fit == Fit::More);
            assert!(
                all_more || total(&plans) <= room + 0.01,
                "{room}: {}",
                total(&plans)
            );
            // Hidden items are only ever trailing ones: `shown` counts from the front.
            for (plan, panel) in plans.iter().zip(&panels) {
                assert!(plan.shown <= panel.buttons.len());
            }
        }
    }

    #[test]
    fn groups_leave_for_the_more_menu_from_the_end() {
        let panels = [
            panel(&[80.0, 80.0]),
            panel(&[80.0, 80.0]),
            panel(&[80.0, 80.0]),
        ];
        let plans = fit(&panels, 200.0);
        let first_more = plans
            .iter()
            .position(|p| p.fit == Fit::More)
            .expect("something moved");
        assert!(plans[first_more..].iter().all(|p| p.fit == Fit::More));
    }

    #[test]
    fn the_same_width_gives_the_same_layout() {
        let panels = [panel(&[80.0, 66.0, 71.0]), panel(&[52.0, 80.0])];
        for room in [150.0, 230.0, 310.0, 420.0] {
            assert_eq!(fit(&panels, room), fit(&panels, room));
        }
    }

    #[test]
    fn a_group_is_not_narrower_than_its_caption() {
        let mut wide_caption = panel(&[50.0]);
        wide_caption.caption = 140.0;
        let plans = fit(&[wide_caption], 2000.0);
        assert_eq!(plans[0].width(), 140.0);
    }
}
