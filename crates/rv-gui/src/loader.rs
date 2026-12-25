//! Loading the project in the background and reloading it on file changes.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use notify::RecursiveMode;
use notify_debouncer_full::{DebounceEventResult, Debouncer, RecommendedCache, new_debouncer};
use rv_analysis::{CallGraph, Insights, Maintainability};
use rv_ir::Project;

pub struct Loaded {
    pub path: PathBuf,
    pub result: anyhow::Result<Arc<Project>>,
    pub elapsed: Duration,
}

/// What is computed after loading and shown by several views. Follows a
/// moment after the project, so that the project is there as soon as it is read.
pub struct Analysis {
    pub calls: CallGraph,
    pub maintainability: Maintainability,
    pub insights: Insights,
    /// The Markdown of `--report`.
    pub report: String,
}

impl Analysis {
    fn new(project: &Project) -> Self {
        let calls = CallGraph::new(project);
        let history = rv_git::history(project)
            .inspect_err(|e| log::info!("no git history: {e:#}"))
            .ok();
        Analysis {
            maintainability: Maintainability::new(project, &calls),
            insights: Insights::new(project, &calls, history.as_ref()),
            report: rv_analysis::report(project),
            calls,
        }
    }
}

enum Message {
    Loaded(Loaded),
    /// For the project loaded last.
    Analysed(Box<Analysis>),
}

pub struct Loader {
    path: Option<PathBuf>,
    /// Incremented when another project is opened; results of older loads are dropped.
    generation: u64,
    ctx: egui::Context,
    done_tx: Sender<(u64, Message)>,
    done_rx: Receiver<(u64, Message)>,
    /// Until the analysis is there as well.
    busy: bool,
    /// A change arrived while loading; load again afterwards.
    dirty: bool,
    change_tx: Sender<()>,
    change_rx: Receiver<()>,
    watcher: Option<Debouncer<notify::RecommendedWatcher, RecommendedCache>>,
    pub watch_error: Option<String>,
}

impl Loader {
    pub fn new(ctx: egui::Context) -> Self {
        let (done_tx, done_rx) = channel();
        let (change_tx, change_rx) = channel();
        Loader {
            path: None,
            generation: 0,
            ctx,
            done_tx,
            done_rx,
            busy: false,
            dirty: false,
            change_tx,
            change_rx,
            watcher: None,
            watch_error: None,
        }
    }

    /// Switch to another project and start loading it.
    pub fn open(&mut self, path: PathBuf) {
        self.generation += 1;
        self.path = Some(path);
        self.busy = false;
        self.dirty = false;
        self.watcher = None;
        self.watch_error = None;
        self.change_rx.try_iter().for_each(drop);
        self.reload();
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn is_busy(&self) -> bool {
        self.busy
    }

    pub fn reload(&mut self) {
        let Some(path) = self.path.clone() else {
            return;
        };
        if self.busy {
            self.dirty = true;
            return;
        }
        self.busy = true;
        let generation = self.generation;
        let tx = self.done_tx.clone();
        let ctx = self.ctx.clone();
        // A fresh thread per load also frees proc-macro2's thread-local span data.
        std::thread::Builder::new()
            .name("rustview-load".into())
            .spawn(move || {
                let t0 = Instant::now();
                let result = rv_syn::load(&path).map(Arc::new);
                let project = result.as_ref().ok().cloned();
                let loaded = Loaded {
                    path,
                    result,
                    elapsed: t0.elapsed(),
                };
                let _ = tx.send((generation, Message::Loaded(loaded)));
                ctx.request_repaint();
                if let Some(project) = project {
                    let analysis = Box::new(Analysis::new(&project));
                    let _ = tx.send((generation, Message::Analysed(analysis)));
                    ctx.request_repaint();
                }
            })
            .expect("spawn loader thread");
    }

    /// Call once per frame. Returns what was finished since: a loaded
    /// project, the analysis of the one loaded last, or both.
    pub fn poll(&mut self) -> (Option<Loaded>, Option<Box<Analysis>>) {
        if self.change_rx.try_iter().count() > 0 {
            self.reload();
        }
        let current = self.generation;
        let (mut project, mut analysis) = (None, None);
        while let Ok((generation, message)) = self.done_rx.try_recv() {
            match message {
                _ if generation != current => {}
                Message::Loaded(loaded) => {
                    match &loaded.result {
                        Ok(p) => self.watch(p),
                        Err(_) => self.busy = false,
                    }
                    project = Some(loaded);
                }
                Message::Analysed(a) => {
                    self.busy = false;
                    analysis = Some(a);
                }
            }
        }
        if !self.busy && std::mem::take(&mut self.dirty) {
            self.reload();
        }
        (project, analysis)
    }

    /// Watch the directories of all loaded files (non-recursively, so that
    /// `target/` with its thousands of directories is never watched).
    fn watch(&mut self, project: &Project) {
        let mut dirs: BTreeSet<PathBuf> = project
            .files
            .iter()
            .filter_map(|f| f.path.parent().map(Path::to_path_buf))
            .collect();
        dirs.extend(project.packages.iter().map(|p| p.root_dir.clone()));

        let tx = self.change_tx.clone();
        let ctx = self.ctx.clone();
        let debouncer = new_debouncer(
            Duration::from_millis(300),
            None,
            move |res: DebounceEventResult| {
                let Ok(events) = res else { return };
                if events
                    .iter()
                    .any(|e| e.paths.iter().any(|p| is_relevant(p)))
                {
                    let _ = tx.send(());
                    ctx.request_repaint();
                }
            },
        );
        self.watcher = None;
        self.watch_error = None;
        match debouncer {
            Ok(mut d) => {
                for dir in &dirs {
                    if let Err(e) = d.watch(dir, RecursiveMode::NonRecursive) {
                        self.watch_error = Some(format!("{}: {e}", dir.display()));
                    }
                }
                self.watcher = Some(d);
            }
            Err(e) => self.watch_error = Some(e.to_string()),
        }
    }
}

fn is_relevant(path: &Path) -> bool {
    let name = path.file_name().unwrap_or_default();
    path.extension().is_some_and(|e| e == "rs") || name == "Cargo.toml"
}
