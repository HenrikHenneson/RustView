//! Command search: type part of a name, get the command.
//!
//! Searches the translated label and the description, so it finds what the
//! user calls a thing in the language on screen. It runs commands exactly as
//! the ribbon does — through the id it returns — and a disabled match is
//! listed with its reason rather than hidden: "it is there, but not now" is
//! the answer to the question the user was asking.

use egui::{vec2, Id, Key, Rect, Ui};

use crate::command::{menu_item, Host};

#[derive(Clone, Default)]
struct Memory {
    text: String,
    highlight: usize,
    /// Where the result list was drawn last frame. While the pointer is over
    /// it the list stays open, though the field has lost focus to the click.
    list: Option<Rect>,
}

const MAX_RESULTS: usize = 10;

pub struct Finder {
    id: Id,
    width: f32,
    hint: &'static str,
}

impl Finder {
    pub fn new(id_salt: impl std::hash::Hash + std::fmt::Debug) -> Finder {
        Finder {
            id: Id::unique(id_salt),
            width: 180.0,
            hint: "",
        }
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Placeholder text, already translated.
    pub fn hint(mut self, hint: &'static str) -> Self {
        self.hint = hint;
        self
    }

    /// Put the cursor into the field — for a shortcut such as Ctrl+F.
    pub fn focus(ctx: &egui::Context, id_salt: impl std::hash::Hash + std::fmt::Debug) {
        ctx.memory_mut(|memory| memory.request_focus(Id::unique(id_salt).with("field")));
    }

    /// The field, and the list below it. Returns the command to run.
    pub fn show(self, ui: &mut Ui, host: &Host) -> Option<&'static str> {
        let mut memory: Memory = ui
            .ctx()
            .data(|data| data.get_temp(self.id))
            .unwrap_or_default();
        let field = egui::TextEdit::singleline(&mut memory.text)
            .id(self.id.with("field"))
            .hint_text(format!("🔍 {}", self.hint))
            .desired_width(self.width);
        let response = ui.add(field);
        if response.changed() {
            memory.highlight = 0;
        }

        let matches = search(host, &memory.text);
        let pointer_on_list = memory
            .list
            .zip(ui.ctx().pointer_hover_pos())
            .is_some_and(|(rect, at)| rect.contains(at));
        let open = !memory.text.trim().is_empty() && (response.has_focus() || pointer_on_list);
        if response.has_focus() {
            keys(ui, &mut memory, matches.len());
        }
        // Enter leaves the field before this frame's key events are read, so
        // it is read from the lost focus instead.
        let entered = response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
        let mut run = matches
            .get(memory.highlight)
            .copied()
            .filter(|id| entered && (host.state)(id).is_enabled());

        memory.list = None;
        if open && run.is_none() {
            let at = response.rect.left_bottom() + vec2(0.0, 2.0);
            let (clicked, rect) = self.list(ui, host, at, &matches, memory.highlight);
            run = clicked;
            memory.list = Some(rect);
        }
        if run.is_some() {
            memory.text.clear();
            memory.list = None;
            ui.memory_mut(|m| m.surrender_focus(self.id.with("field")));
        }
        ui.ctx().data_mut(|data| data.insert_temp(self.id, memory));
        run
    }

    /// The matches as a menu below the field. Returns the one clicked, and
    /// where the list was drawn.
    fn list(
        &self,
        ui: &Ui,
        host: &Host,
        at: egui::Pos2,
        matches: &[&'static str],
        highlight: usize,
    ) -> (Option<&'static str>, Rect) {
        let mut run = None;
        let rows = |ui: &mut Ui| {
            ui.set_min_width(self.width.max(220.0));
            if matches.is_empty() {
                ui.label(egui::RichText::new("—").weak());
            }
            for (k, id) in matches.iter().enumerate() {
                if k == highlight {
                    let rect = ui.available_rect_before_wrap();
                    let row = Rect::from_min_size(rect.min, vec2(rect.width(), 22.0));
                    ui.painter()
                        .rect_filled(row, 3, ui.visuals().widgets.hovered.weak_bg_fill);
                }
                if menu_item(ui, host, id) {
                    run = Some(*id);
                }
            }
        };
        let area = egui::Area::new(self.id.with("list"))
            .order(egui::Order::Foreground)
            .fixed_pos(at);
        let shown = area.show(ui.ctx(), |ui| egui::Frame::menu(ui.style()).show(ui, rows));
        (run, shown.response.rect)
    }
}

/// Arrow keys move the highlight through `count` matches, Escape empties the field.
fn keys(ui: &Ui, memory: &mut Memory, count: usize) {
    let pressed = |key| ui.input(|input| input.key_pressed(key));
    if pressed(Key::ArrowDown) && count > 0 {
        memory.highlight = (memory.highlight + 1).min(count - 1);
    }
    if pressed(Key::ArrowUp) {
        memory.highlight = memory.highlight.saturating_sub(1);
    }
    if pressed(Key::Escape) {
        memory.text.clear();
    }
}

/// Commands matching `query`, best first: a label that starts with it, then
/// a label that contains it, then a description that does.
fn search(host: &Host, query: &str) -> Vec<&'static str> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Vec::new();
    }
    let mut scored: Vec<(u8, usize, &'static str)> = host
        .commands
        .iter()
        .enumerate()
        .filter_map(|(order, command)| {
            let label = (host.text)(command.label).to_lowercase();
            let tip = (host.text)(command.tip).to_lowercase();
            let score = if label.starts_with(&query) {
                0
            } else if label
                .split_whitespace()
                .any(|word| word.starts_with(&query))
            {
                1
            } else if label.contains(&query) {
                2
            } else if tip.contains(&query) {
                3
            } else {
                return None;
            };
            Some((score, order, command.id))
        })
        .collect();
    scored.sort();
    scored
        .into_iter()
        .take(MAX_RESULTS)
        .map(|(_, _, id)| id)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::{Command, State};
    use crate::icon::Icon;

    static COMMANDS: &[Command] = &[
        Command::new("file.save", "Speichern", Icon::Save)
            .tip("Das Modell in seine Datei schreiben"),
        Command::new("geometry.rectangle", "Rechteck hinzufügen", Icon::Rectangle),
        Command::new("view.fit", "Einpassen", Icon::Fit).tip("Ansicht auf das Modell zurücksetzen"),
    ];

    fn host() -> Host<'static> {
        Host {
            commands: COMMANDS,
            state: &|_| State::enabled(),
            text: &|s| s,
        }
    }

    #[test]
    fn a_label_beats_a_description() {
        assert_eq!(search(&host(), "modell"), vec!["file.save", "view.fit"]);
        assert_eq!(search(&host(), "rech"), vec!["geometry.rectangle"]);
    }

    #[test]
    fn a_word_inside_the_label_is_found() {
        assert_eq!(search(&host(), "hinzu"), vec!["geometry.rectangle"]);
    }

    #[test]
    fn nothing_is_searched_for_an_empty_query() {
        assert!(search(&host(), "  ").is_empty());
    }
}
