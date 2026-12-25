//! The colours the widgets draw with.
//!
//! A palette is handed to each widget rather than read from a global, so an
//! application with its own design tokens maps them once and the crate never
//! guesses. Without one, [`Palette::from_visuals`] derives a usable set from
//! egui's own visuals, which is what a new project gets for free.

use egui::{Color32, Visuals};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    /// Background of the ribbon's command area.
    pub bar: Color32,
    /// Background of the tab row above it, and of the tree.
    pub panel: Color32,
    pub text: Color32,
    /// Group captions, details, disabled commands.
    pub text_weak: Color32,
    /// The selected tab's underline, the selected row's bar, icon highlights.
    pub accent: Color32,
    pub hover: Color32,
    /// A pressed tool, a selected row.
    pub active: Color32,
    pub border: Color32,
}

impl Palette {
    pub fn from_visuals(visuals: &Visuals) -> Palette {
        Palette {
            bar: visuals.panel_fill,
            panel: visuals.window_fill,
            text: visuals.text_color(),
            text_weak: visuals.weak_text_color(),
            accent: visuals.selection.stroke.color,
            hover: visuals.widgets.hovered.weak_bg_fill,
            active: visuals.selection.bg_fill,
            border: visuals.widgets.noninteractive.bg_stroke.color,
        }
    }

    /// The colour of an icon or label in the given state.
    pub(crate) fn ink(&self, enabled: bool) -> Color32 {
        if enabled {
            self.text
        } else {
            self.text_weak.gamma_multiply(0.7)
        }
    }
}
