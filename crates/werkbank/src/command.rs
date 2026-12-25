//! Commands: described once, asked about through [`Host`], shown anywhere.

use egui::{Context, Key, KeyboardShortcut, Modifiers, RichText, Ui};

use crate::icon::{self, Icon};
use crate::palette::Palette;

/// Everything that does not change while the program runs.
///
/// The texts are keys for the application's translation, handed to
/// [`Host::text`] before they are shown, so a table of commands can be a
/// `static` in whatever language the source is written in.
#[derive(Clone, Copy, Debug)]
pub struct Command {
    pub id: &'static str,
    pub label: &'static str,
    /// A shorter label for the ribbon's tall buttons, where two short lines
    /// fit and one long one does not. The menus and the search keep `label`.
    pub ribbon: Option<&'static str>,
    /// One sentence for the tooltip and the search. May be empty.
    pub tip: &'static str,
    pub icon: Icon,
    pub shortcut: Option<KeyboardShortcut>,
}

impl Command {
    pub const fn new(id: &'static str, label: &'static str, icon: Icon) -> Command {
        Command {
            id,
            label,
            ribbon: None,
            tip: "",
            icon,
            shortcut: None,
        }
    }

    pub const fn ribbon(mut self, label: &'static str) -> Command {
        self.ribbon = Some(label);
        self
    }

    pub const fn tip(mut self, tip: &'static str) -> Command {
        self.tip = tip;
        self
    }

    pub const fn shortcut(mut self, modifiers: Modifiers, key: Key) -> Command {
        self.shortcut = Some(KeyboardShortcut::new(modifiers, key));
        self
    }
}

/// What a command is like right now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    /// Why it cannot run. `Some` disables it, and the reason is shown where
    /// the command is — a greyed button that does not say why is a question
    /// the user has to answer by trying everything else first.
    pub disabled: Option<String>,
    /// Pressed: the tool that is active, the view that is shown, an option
    /// that is on.
    pub active: bool,
}

impl State {
    pub fn enabled() -> State {
        State::default()
    }

    pub fn disabled(reason: impl Into<String>) -> State {
        State {
            disabled: Some(reason.into()),
            active: false,
        }
    }

    /// Enabled, pressed when `on`.
    pub fn active(on: bool) -> State {
        State {
            disabled: None,
            active: on,
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.disabled.is_none()
    }
}

/// The application, as the widgets see it: the command list, a state for
/// each command, and its translation.
///
/// Closures rather than a trait, so the application can be borrowed
/// immutably for these while `ui` is borrowed mutably for drawing.
pub struct Host<'a> {
    pub commands: &'static [Command],
    pub state: &'a dyn Fn(&str) -> State,
    pub text: &'a dyn Fn(&'static str) -> &'static str,
}

impl Host<'_> {
    pub fn command(&self, id: &str) -> Option<&'static Command> {
        self.commands.iter().find(|command| command.id == id)
    }

    /// The tooltip of a command: label, description, shortcut, and the
    /// reason it is disabled if it is.
    pub(crate) fn tooltip(&self, ui: &mut Ui, command: &Command, state: &State) {
        ui.set_max_width(280.0);
        ui.label(RichText::new((self.text)(command.label)).strong());
        if !command.tip.is_empty() {
            ui.label((self.text)(command.tip));
        }
        if let Some(shortcut) = &command.shortcut {
            ui.label(RichText::new(ui.ctx().format_shortcut(shortcut)).weak());
        }
        if let Some(reason) = &state.disabled {
            ui.label(RichText::new(reason).italics());
        }
    }
}

/// A command as a row of a menu: icon, label, shortcut. Returns whether it
/// was clicked; a disabled one cannot be, and says why on hover.
pub fn menu_item(ui: &mut Ui, host: &Host, id: &str) -> bool {
    let Some(command) = host.command(id) else {
        debug_assert!(false, "unknown command {id}");
        return false;
    };
    let state = (host.state)(id);
    let enabled = state.is_enabled();
    let palette = Palette::from_visuals(ui.visuals());
    let font = egui::TextStyle::Button.resolve(ui.style());
    let label = (host.text)(command.label);
    let shortcut = command.shortcut.map(|s| ui.ctx().format_shortcut(&s));
    let painter = ui.painter();
    let label_galley =
        painter.layout_no_wrap(label.to_string(), font.clone(), palette.ink(enabled));
    let shortcut_galley =
        shortcut.map(|s| painter.layout_no_wrap(s, font.clone(), palette.text_weak));
    let shortcut_width = shortcut_galley.as_ref().map_or(0.0, |g| g.size().x + 24.0);

    const ICON: f32 = 16.0;
    let height = ui.spacing().interact_size.y.max(22.0);
    let width =
        (6.0 + ICON + 8.0 + label_galley.size().x + shortcut_width + 8.0).max(ui.available_width());
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), sense);

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if state.active {
            painter.rect_filled(rect, 3, palette.active);
        } else if response.hovered() && enabled {
            painter.rect_filled(rect, 3, palette.hover);
        }
        let icon_rect = egui::Rect::from_center_size(
            egui::pos2(rect.left() + 6.0 + ICON / 2.0, rect.center().y),
            egui::vec2(ICON, ICON),
        );
        icon::paint(
            painter,
            icon_rect,
            command.icon,
            palette.ink(enabled),
            palette.accent,
        );
        let text_at = egui::pos2(
            icon_rect.right() + 8.0,
            rect.center().y - label_galley.size().y / 2.0,
        );
        painter.galley(text_at, label_galley, palette.text);
        if let Some(galley) = shortcut_galley {
            let at = egui::pos2(
                rect.right() - 8.0 - galley.size().x,
                rect.center().y - galley.size().y / 2.0,
            );
            painter.galley(at, galley, palette.text_weak);
        }
    }
    let response = response.on_hover_ui(|ui| host.tooltip(ui, command, &state));
    if response.clicked() {
        ui.close();
        return true;
    }
    false
}

/// The command whose shortcut was pressed this frame, if it may run.
///
/// Longer chords are tried first, so Ctrl+Shift+S is not taken by Ctrl+S.
/// A shortcut without Ctrl or Alt is a plain key, and that belongs to a text
/// field while one has focus: typing "r" into a name must not draw a
/// rectangle.
pub fn shortcut_pressed(ctx: &Context, host: &Host) -> Option<&'static str> {
    let typing = ctx.egui_wants_keyboard_input();
    let mut chords: Vec<&'static Command> = host
        .commands
        .iter()
        .filter(|command| command.shortcut.is_some())
        .collect();
    chords.sort_by_key(|command| {
        let m = command.shortcut.map(|s| s.modifiers).unwrap_or_default();
        std::cmp::Reverse(m.ctrl as u8 + m.command as u8 + m.shift as u8 + m.alt as u8)
    });
    for command in chords {
        let shortcut = command.shortcut?;
        let plain =
            !(shortcut.modifiers.command || shortcut.modifiers.ctrl || shortcut.modifiers.alt);
        if plain && typing {
            continue;
        }
        if (host.state)(command.id).is_enabled()
            && ctx.input_mut(|input| input.consume_shortcut(&shortcut))
        {
            return Some(command.id);
        }
    }
    None
}
