//! What is measured, how branching complexity and nesting are counted, and
//! the limits it is measured against.

use rv_ir::{Body, ExitKind, FrameRole, NodeId, NodeKind, StmtKind, StructKind};

/// Where a value stands against its [`Limit`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Ok,
    OverTarget,
    OverLimit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limit {
    /// Values up to this are fine.
    pub target: u32,
    /// Values above this should be fixed.
    pub max: u32,
}

impl Limit {
    pub fn level(self, value: u32) -> Level {
        if value > self.max {
            Level::OverLimit
        } else if value > self.target {
            Level::OverTarget
        } else {
            Level::Ok
        }
    }
}

/// What is measured on a function.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Measure {
    Lines,
    Complexity,
    Nesting,
    Params,
}

impl Measure {
    pub const ALL: [Measure; 4] = [
        Measure::Lines,
        Measure::Complexity,
        Measure::Nesting,
        Measure::Params,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Measure::Lines => "lines",
            Measure::Complexity => "complexity",
            Measure::Nesting => "nesting",
            Measure::Params => "parameters",
        }
    }

    /// The measure named `label` (as in [`Measure::label`]).
    pub fn from_label(label: &str) -> Option<Measure> {
        Measure::ALL.into_iter().find(|m| m.label() == label)
    }

    /// The Clippy lint that says the same; allowing it accepts the measure.
    pub fn lint(self) -> &'static str {
        match self {
            Measure::Lines => "clippy::too_many_lines",
            Measure::Complexity => "clippy::cognitive_complexity",
            Measure::Nesting => "clippy::excessive_nesting",
            Measure::Params => "clippy::too_many_arguments",
        }
    }

    fn bit(self) -> u8 {
        1 << self as u8
    }
}

/// A set of [`Measure`]s.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Measures(u8);

impl Measures {
    pub fn contains(self, m: Measure) -> bool {
        self.0 & m.bit() != 0
    }

    pub fn insert(&mut self, m: Measure) {
        self.0 |= m.bit();
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// The measures in `self` or `other`.
    pub fn union(self, other: Measures) -> Measures {
        Measures(self.0 | other.0)
    }

    pub fn iter(self) -> impl Iterator<Item = Measure> {
        Measure::ALL.into_iter().filter(move |&m| self.contains(m))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// Lines of a function body.
    pub fn_lines: Limit,
    /// See [`complexity`].
    pub complexity: Limit,
    /// See [`nesting`].
    pub nesting: Limit,
    /// Parameters without `self`.
    pub params: Limit,
    /// Lines of a source file without its test-only items.
    pub file_lines: Limit,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            fn_lines: Limit {
                target: 60,
                max: 120,
            },
            complexity: Limit {
                target: 15,
                max: 30,
            },
            nesting: Limit { target: 4, max: 6 },
            params: Limit { target: 5, max: 7 },
            file_lines: Limit {
                target: 500,
                max: 1000,
            },
        }
    }
}

impl Limits {
    pub fn of(&self, measure: Measure) -> Limit {
        match measure {
            Measure::Lines => self.fn_lines,
            Measure::Complexity => self.complexity,
            Measure::Nesting => self.nesting,
            Measure::Params => self.params,
        }
    }
}

/// Nesting depth of structures in a body: loops, branches, closures and
/// blocks inside each other (the function itself is 0).
pub fn nesting(body: &Body) -> u32 {
    fn below(body: &Body, id: NodeId, depth: u32) -> u32 {
        let node = body.node(id);
        let own = match node.kind {
            NodeKind::Structure { .. } if id != body.root => depth + 1,
            _ => depth,
        };
        node.children
            .iter()
            .map(|&c| below(body, c, own))
            .max()
            .unwrap_or(0)
            .max(own)
    }
    below(body, body.root, 0)
}

/// Branching complexity in the spirit of "cognitive complexity": every loop,
/// `if` and `match` counts 1 plus its nesting level; every further
/// `else if` / `else`, every `let … else` and every labeled `break` /
/// `continue` (as a statement or as the value of a branch) counts 1.
/// Closures and `async` blocks only deepen the nesting, other blocks do not
/// even do that. A flat sequence of statements is 0, however long.
///
/// Only what the body shows as structures is seen: a closure whose body is
/// neither a block nor a branch or loop is part of its statement, and so is
/// a macro call unless its arguments are known to be expressions. The
/// README describes these rules for users; keep it in step.
pub fn complexity(body: &Body) -> u32 {
    fn below(body: &Body, id: NodeId, level: u32) -> u32 {
        let node = body.node(id);
        let (own, inner) = match &node.kind {
            NodeKind::Structure { kind, .. } => structure_cost(body, id, kind, level),
            NodeKind::Stmt {
                kind:
                    StmtKind::Exit(
                        ExitKind::Break { label: Some(_) } | ExitKind::Continue { label: Some(_) },
                    ),
            } => (1, level),
            NodeKind::Stmt { .. } | NodeKind::Frame { .. } => (0, level),
        };
        own + node
            .children
            .iter()
            .map(|&c| below(body, c, inner))
            .sum::<u32>()
    }
    below(body, body.root, 0)
}

/// (cost of the structure itself, nesting level of what is inside it)
fn structure_cost(body: &Body, id: NodeId, kind: &StructKind, level: u32) -> (u32, u32) {
    match kind {
        StructKind::Function | StructKind::Block { .. } | StructKind::Unsafe => (0, level),
        StructKind::Closure { .. } | StructKind::Async { .. } => (0, level + 1),
        StructKind::LetElse => (1, level + 1),
        StructKind::Loop { .. }
        | StructKind::While { .. }
        | StructKind::For { .. }
        | StructKind::Match => (1 + level, level + 1),
        StructKind::If => {
            let branches = body
                .node(id)
                .children
                .iter()
                .filter(|&&c| {
                    matches!(
                        body.node(c).kind,
                        NodeKind::Frame {
                            role: FrameRole::Case { .. } | FrameRole::Else
                        }
                    )
                })
                .count() as u32;
            (level + branches.max(1), level + 1)
        }
    }
}
