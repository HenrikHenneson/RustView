//! Small widgets that several views use.

use egui::{Response, RichText, Ui};

/// The line above a drawing: what is shown and how to read it.
pub fn header_line(ui: &mut Ui, contents: impl FnOnce(&mut Ui)) {
    egui::Frame::NONE
        .inner_margin(egui::Margin::symmetric(8, 4))
        .show(ui, |ui| ui.horizontal_wrapped(contents));
}

/// Spinner in the middle of a panel whose content is still being loaded.
pub fn loading(ui: &mut Ui) {
    ui.centered_and_justified(|ui| ui.spinner());
}

/// Link in the monospace font, as used for names from the code.
pub fn mono_link(ui: &mut Ui, text: impl Into<String>) -> Response {
    ui.link(RichText::new(text).monospace())
}
