//! RustView: LabVIEW-style structural view of Rust code (analysis and display only).

// Release builds started by double click should not open a console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::{Path, PathBuf};

use anyhow::Context;
use clap::{Parser, Subcommand};
use rv_analysis::maintainability::baseline::Baseline;

#[derive(Parser)]
#[command(version, about, args_conflicts_with_subcommands = true)]
struct Cli {
    #[command(subcommand)]
    command: Option<Cmd>,

    /// Cargo project directory (package or workspace) or a single .rs file.
    /// Without it, RustView starts with the project selection screen.
    path: Option<PathBuf>,

    /// Command used to open a location in an editor. Placeholders: {file} {line} {col}.
    #[arg(long, default_value = rv_gui::DEFAULT_EDITOR)]
    editor: String,

    /// Select this function after loading, e.g. `ec_task::ethercat_task`.
    #[arg(long)]
    select: Option<String>,

    /// Start with the project-wide overview of threads and tasks:
    /// `graph` (default), `communication` or `functions`.
    #[arg(long, num_args = 0..=1, default_missing_value = "graph", value_name = "VIEW")]
    threads: Option<String>,

    /// Start with the call graph on module level, optionally showing the
    /// functions of one module (e.g. `ec_task`).
    #[arg(long, num_args = 0..=1, default_missing_value = "", value_name = "MODULE")]
    callgraph: Option<String>,

    /// Show statements as data flow of their expressions from the start.
    #[arg(long)]
    expressions: bool,

    /// Start with this view instead of the function diagram.
    #[arg(long, value_enum, value_name = "TAB")]
    tab: Option<Tab>,

    /// Colors of the window (default: as last time, at first as the system).
    #[arg(long, value_enum)]
    theme: Option<Theme>,

    /// Write a picture of the window to this PNG file once the project is
    /// loaded and shown, and quit.
    #[arg(long, value_name = "FILE")]
    screenshot: Option<PathBuf>,

    /// Write SVG and PNG files of the overviews (and of the `--select`ed
    /// function) to this directory instead of opening a window.
    #[arg(long, value_name = "DIR")]
    export: Option<PathBuf>,

    /// Write a compact Markdown report (threads, channels, shared state,
    /// modules, hot spots, names to search for) to FILE or, without FILE,
    /// to stdout, instead of opening a window. Meant as a starting point
    /// for LLM assistants and new readers.
    #[arg(long, num_args = 0..=1, default_missing_value = "-", value_name = "FILE")]
    report: Option<PathBuf>,

    /// Write the maintainability of the project as Markdown to FILE or, without
    /// FILE, to stdout, instead of opening a window: score, and the
    /// functions, files and module cycles over the targets.
    #[arg(long, num_args = 0..=1, default_missing_value = "-", value_name = "FILE")]
    maintainability: Option<PathBuf>,

    /// With `--maintainability`: exit with status 1 if a function or file is over a
    /// limit or modules call each other in a cycle (for CI).
    #[arg(long, requires = "maintainability")]
    gate: bool,

    /// With `--maintainability`: compare with an earlier state, an output of
    /// `--maintainability --format json`. `--gate` then only fails for findings
    /// that are new or have grown since.
    #[arg(long, requires = "maintainability", value_name = "FILE")]
    baseline: Option<PathBuf>,

    /// Write where work on the project is expensive or risky as Markdown to FILE
    /// or, without FILE, to stdout: files that are complex and change often
    /// (from the git history), files that change together, duplicated code,
    /// panics and unsafe, hub modules, tests per package.
    #[arg(long, num_args = 0..=1, default_missing_value = "-", value_name = "FILE", conflicts_with = "maintainability")]
    insights: Option<PathBuf>,

    /// With `--maintainability` or `--insights`: `markdown` (default) or `json`
    /// (everything, for tools and CI).
    #[arg(long, value_enum, default_value = "markdown")]
    format: Format,
}

#[derive(Clone, Copy, clap::ValueEnum)]
enum Format {
    Markdown,
    Json,
}

#[derive(Clone, Copy, clap::ValueEnum)]
enum Tab {
    Report,
    Maintainability,
    Insights,
    Map,
}

#[derive(Clone, Copy, clap::ValueEnum)]
enum Theme {
    Light,
    Dark,
}

#[derive(Subcommand)]
enum Cmd {
    /// Run as MCP server over stdin/stdout for AI coding assistants (e.g.
    /// `claude mcp add rustview -- rustview mcp`). Answers questions about
    /// threads, channels, shared state, callers and the nesting of functions.
    Mcp {
        /// Cargo project directory; default: the current directory.
        path: Option<PathBuf>,
    },
}

fn main() -> anyhow::Result<()> {
    // As MCP server stdin/stdout are the pipes to the client: no console.
    let mcp = std::env::args().nth(1).as_deref() == Some("mcp");
    if !mcp {
        attach_parent_console();
    }
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    let cli = Cli::parse();
    if let Some(Cmd::Mcp { path }) = cli.command {
        return rv_mcp::serve(path.unwrap_or_else(|| PathBuf::from(".")));
    }
    let project_path = || cli.path.clone().unwrap_or_else(|| PathBuf::from("."));
    if let Some(out) = &cli.report {
        let project = rv_syn::load(&project_path())?;
        return write_text(out, &rv_analysis::report(&project));
    }
    if let Some(out) = &cli.maintainability {
        return maintainability(&project_path(), out, &cli);
    }
    if let Some(out) = &cli.insights {
        return insights(&project_path(), out, cli.format);
    }
    if let Some(dir) = &cli.export {
        for file in rv_gui::export_all(&project_path(), dir, cli.select.as_deref())? {
            println!("{}", file.display());
        }
        return Ok(());
    }
    let editor = rv_gui::EditorCommand::parse(&cli.editor)?;
    rv_gui::run(rv_gui::Options {
        path: cli.path,
        editor,
        select: cli.select,
        threads: cli.threads,
        callgraph: cli.callgraph,
        expressions: cli.expressions,
        dark: cli.theme.map(|t| matches!(t, Theme::Dark)),
        screenshot: cli.screenshot,
        tab: cli.tab.map(|t| match t {
            Tab::Report => rv_gui::StartTab::Report,
            Tab::Maintainability => rv_gui::StartTab::Maintainability,
            Tab::Insights => rv_gui::StartTab::Insights,
            Tab::Map => rv_gui::StartTab::Map,
        }),
    })
    .map_err(|e| anyhow::anyhow!("{e}"))
}

/// `--maintainability`: writes the maintainability report; with `--gate`, findings
/// over a limit (with `--baseline` only new or grown ones) end the process with
/// status 1.
fn maintainability(path: &Path, out: &Path, cli: &Cli) -> anyhow::Result<()> {
    // Read first: `out` may be the same file.
    let baseline = cli.baseline.as_deref().map(read_baseline).transpose()?;
    let project = rv_syn::load(path)?;
    let calls = rv_analysis::CallGraph::new(&project);
    let maintainability = rv_analysis::Maintainability::new(&project, &calls);
    let compared = baseline.map(|b| b.compare(&project, &maintainability));
    let text = match cli.format {
        Format::Markdown => {
            let compared = compared.as_ref().map(|c| c.markdown()).unwrap_or_default();
            rv_analysis::maintainability_report(&project, &maintainability) + &compared
        }
        Format::Json => rv_analysis::maintainability_json(&project, &maintainability),
    };
    write_text(out, &text)?;
    let (violations, what) = match &compared {
        Some(c) => (c.regressions.len(), "new or grown finding(s)"),
        None => (maintainability.violations(), "finding(s)"),
    };
    if cli.gate && violations > 0 {
        eprintln!("maintainability: {violations} {what} over a limit");
        for r in compared.iter().flat_map(|c| &c.regressions) {
            eprintln!("  {r}");
        }
        std::process::exit(1);
    }
    Ok(())
}

fn read_baseline(file: &Path) -> anyhow::Result<Baseline> {
    let name = file.display();
    let text = std::fs::read_to_string(file).with_context(|| format!("reading {name}"))?;
    Baseline::parse(&text).map_err(|e| anyhow::anyhow!("baseline {name}: {e}"))
}

/// `--insights`: where work on the project is expensive or risky.
fn insights(path: &Path, out: &Path, format: Format) -> anyhow::Result<()> {
    let project = rv_syn::load(path)?;
    let calls = rv_analysis::CallGraph::new(&project);
    let history = rv_git::history(&project)
        .inspect_err(|e| log::warn!("no git history: {e:#}"))
        .ok();
    let insights = rv_analysis::Insights::new(&project, &calls, history.as_ref());
    let text = match format {
        Format::Markdown => rv_analysis::insights_report(&project, &insights),
        Format::Json => rv_analysis::insights_json(&project, &insights),
    };
    write_text(out, &text)
}

/// Writes to `out`, or to stdout for `-`.
fn write_text(out: &Path, text: &str) -> anyhow::Result<()> {
    if out.as_os_str() == "-" {
        print!("{text}");
    } else {
        std::fs::write(out, text)?;
    }
    Ok(())
}

/// With the "windows" subsystem there is no console. When started from a
/// terminal, reuse that one so `--help` and log output still show up.
#[cfg(windows)]
fn attach_parent_console() {
    use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
    // SAFETY: takes no pointers and only changes which console this process
    // uses. Fails harmlessly when there is no parent one (double click).
    unsafe {
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

#[cfg(not(windows))]
fn attach_parent_console() {}
