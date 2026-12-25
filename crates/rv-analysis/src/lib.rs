//! Analyses on `rv-ir` bodies. Independent of the frontend: a future
//! rust-analyzer backend feeds the same functions.

pub mod concurrency;
pub mod dataflow;
pub mod insights;
mod locate;
pub mod maintainability;
pub mod modules;
pub mod program;
pub mod query;
pub mod report;

pub use concurrency::{
    Channel, ChannelUse, Concurrency, End, SharedGroup, SharedUse, Spawn, SpawnKind, concurrency,
};
pub use dataflow::{Binding, DataFlow, Edge, EdgeKind, data_flow};
pub use insights::{Insights, insights_json, insights_report};
pub use maintainability::{Maintainability, maintainability_json, maintainability_report};
pub use modules::{ModuleEdge, ModuleGraph, ModuleNode, crates, module_graph};
pub use program::{
    CallGraph, ChannelComm, Facts, JoinComm, Link, LinkKind, Program, Resource, SharedComm, Site,
    Thread, entry_points, op_effect, op_meaning, op_writes, program,
};
pub use report::{Parts, programs, report, report_with};
