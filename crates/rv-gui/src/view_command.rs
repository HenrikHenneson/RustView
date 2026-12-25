//! Commands every view with a canvas understands.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewCommand {
    ZoomIn,
    ZoomOut,
    /// Back to 100 %.
    ZoomReset,
    /// Show everything.
    Fit,
    /// Save the whole drawing as SVG or PNG.
    Export,
}
