//! `syn`-based frontend for RustView.
//!
//! Purely syntactic: macros are not expanded, `cfg`s are not evaluated (except
//! that `#[cfg(test)]` code is counted instead of shown) and no names or types
//! are resolved.

use std::path::{Path, PathBuf};

use anyhow::Result;
use rv_ir::Project;

mod body;
mod cargo;
mod exprtree;
mod manifest;
mod modtree;
mod source;
mod text;
mod vars;

pub use cargo::{PackageSpec, TargetSpec};

/// Load the project at `path`: a directory containing `Cargo.toml` (package or
/// workspace) or a single `.rs` file.
pub fn load(path: &Path) -> Result<Project> {
    let path = normalize_path(path);
    let (specs, diagnostics) = cargo::discover(&path)?;
    let mut project = modtree::build(&path, &specs, None);
    project.diagnostics.splice(0..0, diagnostics);
    let manifest = path.join("Cargo.toml");
    if manifest.is_file() {
        project.maintainability = manifest::maintainability_config(&manifest);
    }
    // proc-macro2 keeps a thread-local map of every parsed file for span
    // lookups. All spans have been converted to rv-ir spans by now.
    proc_macro2::extra::invalidate_current_thread_spans();
    Ok(project)
}

/// Absolute path without the `\\?\` prefix `canonicalize` adds on Windows.
pub fn normalize_path(path: &Path) -> PathBuf {
    let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    source::strip_verbatim(&path)
}

/// Load from already discovered package specs (no `cargo` invocation).
pub fn load_specs(root: &Path, specs: &[PackageSpec]) -> Project {
    let project = modtree::build(root, specs, None);
    proc_macro2::extra::invalidate_current_thread_spans();
    project
}

/// The maintainability settings in the `Cargo.toml` text `manifest` (for tests).
pub fn maintainability_config_str(manifest: &str) -> rv_ir::MaintainabilityConfig {
    match manifest.parse::<toml::Table>() {
        Ok(table) => manifest::maintainability_config_of(&table, Path::new("Cargo.toml")),
        Err(e) => rv_ir::MaintainabilityConfig {
            problems: vec![format!("Cargo.toml: {e}")],
            ..Default::default()
        },
    }
}

/// Treat `text` as a single-file crate (for tests and snippets).
pub fn load_str(text: &str) -> Project {
    let path = PathBuf::from("snippet.rs");
    let spec = cargo::single_file(&path);
    let project = modtree::build(Path::new("."), &[spec], Some((path, text.to_string())));
    proc_macro2::extra::invalidate_current_thread_spans();
    project
}
