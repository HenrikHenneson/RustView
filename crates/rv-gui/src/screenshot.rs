//! `--screenshot FILE`: a picture of the window without anyone clicking,
//! for the documentation and for checking a build.

use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context as _, Result};
use egui::{ColorImage, Context, ScreenshotCallback, ViewportCommand};

/// Frames drawn after everything is loaded, so that panels, "Fit" and the
/// syntax highlighting have settled.
const SETTLE: u32 = 40;

pub struct Screenshot {
    target: PathBuf,
    frames: u32,
}

impl Screenshot {
    pub fn new(target: PathBuf) -> Self {
        Screenshot { target, frames: 0 }
    }

    /// Call once per frame. Takes the picture when `ready` for long enough,
    /// writes it when it arrives and closes the window.
    pub fn advance(&mut self, ctx: &Context, ready: bool) {
        self.frames += u32::from(ready);
        if self.frames == SETTLE {
            let (target, ctx_then) = (self.target.clone(), ctx.clone());
            let taken = ScreenshotCallback::new(move |image| {
                if let Err(e) = write(&target, &image) {
                    log::error!("{e:#}");
                }
                ctx_then.send_viewport_cmd(ViewportCommand::Close);
                ctx_then.request_repaint();
            });
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(taken));
        }
        ctx.request_repaint_after(Duration::from_millis(20));
    }
}

fn write(target: &Path, image: &ColorImage) -> Result<()> {
    let [width, height] = image.size.map(|n| n as u32);
    let mut pixels =
        resvg::tiny_skia::Pixmap::new(width, height).context("the picture is empty")?;
    for (to, from) in pixels
        .data_mut()
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(&image.pixels)
    {
        *to = from.to_array();
    }
    pixels
        .save_png(target)
        .with_context(|| format!("writing {}", target.display()))
}
