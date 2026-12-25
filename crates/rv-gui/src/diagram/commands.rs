//! What the ribbon does to the diagram: expansion, expression level, zoom
//! and export.

use rv_ir::{Body, FnId, NodeId, NodeKind, Project};

use super::DiagramView;
use crate::view_command::ViewCommand;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiagramCommand {
    View(ViewCommand),
    ExpandAll,
    CollapseAll,
    /// Expand from the outside in until enough is visible.
    AutoExpand,
    /// Expression level for the structure around the selection, or for the
    /// whole function.
    Expressions,
}

impl DiagramView {
    /// Changes the view of function `f` (nothing for one without body).
    pub fn command(&mut self, project: &Project, f: FnId, command: DiagramCommand) {
        let func = project.function(f);
        let Some(body) = &func.body else { return };
        // "Fit" refers to the diagram and canvas of the last frame.
        let canvas = self.canvas.filter(|c| c.is_positive()).map(|c| c.size());
        let fit = self.model.layout_size().zip(canvas);
        let target = self.expression_target(body);
        let view = self.view_of(&func.qual_path, body).0;
        match command {
            DiagramCommand::ExpandAll => view.expand_all(body),
            DiagramCommand::CollapseAll => view.collapse_all(body),
            DiagramCommand::AutoExpand => view.auto_expand(body),
            DiagramCommand::Expressions => view.toggle_expressions(target),
            DiagramCommand::View(ViewCommand::ZoomIn) => view.zoom_in(),
            DiagramCommand::View(ViewCommand::ZoomOut) => view.zoom_out(),
            DiagramCommand::View(ViewCommand::ZoomReset) => view.reset_zoom(),
            DiagramCommand::View(ViewCommand::Fit) => {
                if let Some((diagram, canvas)) = fit {
                    view.fit(diagram, canvas);
                }
            }
            DiagramCommand::View(ViewCommand::Export) => self.export_requested = true,
        }
    }

    /// Whether [`DiagramCommand::Expressions`] would switch the level off.
    pub fn shows_expressions(&self, project: &Project, f: FnId) -> bool {
        let func = project.function(f);
        func.body.as_ref().is_some_and(|body| {
            let target = self.expression_target(body);
            self.views
                .get(&func.qual_path)
                .is_some_and(|v| v.state.expressions.contains(&target))
        })
    }

    fn expression_target(&self, body: &Body) -> NodeId {
        self.selected
            .filter(|n| n.index() < body.nodes.len())
            .and_then(|n| enclosing_structure(body, n))
            .unwrap_or(body.root)
    }
}

/// `node` itself or the closest structure around it.
fn enclosing_structure(body: &Body, node: NodeId) -> Option<NodeId> {
    let mut cur = Some(node);
    while let Some(x) = cur {
        if matches!(body.node(x).kind, NodeKind::Structure { .. }) {
            return Some(x);
        }
        cur = body.node(x).parent;
    }
    None
}
