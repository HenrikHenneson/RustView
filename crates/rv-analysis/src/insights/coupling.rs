//! How modules depend on each other through calls: the number of modules
//! that call into one (afferent coupling) and that it calls (efferent), and
//! the instability `out / (in + out)` after Robert C. Martin.

use std::collections::{BTreeMap, BTreeSet};

use rv_ir::{ModuleId, Project};

use crate::CallGraph;

/// A module with this many callers and this many callees is a hub: a change
/// in it reaches far, and changes elsewhere reach it.
pub const HUB: usize = 3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModuleCoupling {
    pub module: ModuleId,
    /// Modules with functions that call this one.
    pub callers: Vec<ModuleId>,
    /// Modules this one calls.
    pub callees: Vec<ModuleId>,
}

impl ModuleCoupling {
    /// 0: only used by others (hard to change), 1: only uses others.
    pub fn instability(&self) -> f32 {
        let (callers, callees) = (self.callers.len() as f32, self.callees.len() as f32);
        callees / (callers + callees).max(1.0)
    }

    pub fn is_hub(&self) -> bool {
        self.callers.len().min(self.callees.len()) >= HUB
    }
}

/// Modules with calls to or from others, the most connected first. Calls
/// matched by the name of the method alone are left out.
pub(super) fn find(project: &Project, calls: &CallGraph) -> Vec<ModuleCoupling> {
    let mut callers: BTreeMap<ModuleId, BTreeSet<ModuleId>> = BTreeMap::new();
    let mut callees: BTreeMap<ModuleId, BTreeSet<ModuleId>> = BTreeMap::new();
    for e in calls.edges.iter().filter(|e| !e.guessed) {
        let from = project.function(e.caller).module;
        let to = project.function(e.callee).module;
        if from != to {
            callees.entry(from).or_default().insert(to);
            callers.entry(to).or_default().insert(from);
        }
    }
    let list = |map: &BTreeMap<ModuleId, BTreeSet<ModuleId>>, m| -> Vec<ModuleId> {
        map.get(&m).into_iter().flatten().copied().collect()
    };
    let modules: BTreeSet<ModuleId> = callers.keys().chain(callees.keys()).copied().collect();
    let mut found: Vec<ModuleCoupling> = modules
        .into_iter()
        .map(|module| ModuleCoupling {
            module,
            callers: list(&callers, module),
            callees: list(&callees, module),
        })
        .collect();
    found.sort_by_key(|m| {
        let (a, b) = (m.callers.len(), m.callees.len());
        (std::cmp::Reverse((a * b, a + b)), m.module)
    });
    found
}
