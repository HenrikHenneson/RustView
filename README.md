# RustView

LabVIEW-style structural view of Rust code — nesting, data flow and
parallelism of a program at a glance — plus a token-saving
[project report](#report-for-llm-assistants-and-new-readers) for LLM coding
assistants: threads, channels, shared state and hot spots with `file:line`
references in a few thousand tokens, instead of dozens of searches through
the code. It also measures [maintainability](#maintainability) and points out
where a project is [expensive or risky to change](#insights). Analysis and display only — no editing, no code generation.

![Function diagram: nested structures, data wires and a thread lane](docs/screenshots/diagram.png)

## Why

Rust projects grow fast — especially with LLM assistance, where a working
program with threads, channels, shared state and deeply nested control flow
can appear in an afternoon. Writing the code is no longer the bottleneck;
understanding it is. Reading file after file does not tell you which thread
runs which function, who sends to whom, or where a loop really ends.

RustView reads the existing code and draws its structure the way LabVIEW
shows a program: nested frames for loops and branches, wires for data flow,
parallel lanes for threads, and a whole-program view of how the threads talk
to each other. It is meant for navigating code you did not (fully) write
yourself — to see the shape first and then jump to the right line.

The same analysis is available as a short Markdown
[report](#report-for-llm-assistants-and-new-readers): threads, channels,
shared state, modules and hot spots with `file:line` references and the names
to search for. It gives an AI coding assistant (or a new team member) the
map of a project before the first question, instead of rediscovering it with
dozens of searches.

## Screenshots

Shown on RustView's own source.

| | |
|---|---|
| ![Threads](docs/screenshots/threads.png) | ![Communication](docs/screenshots/communication.png) |
| **Threads:** which thread starts which, channels and shared state | **Communication:** thread × thread matrix with the objects they share |
| ![Call graph](docs/screenshots/callgraph.png) | ![Report](docs/screenshots/report.png) |
| **Call graph:** modules of a crate in layers, thread starters marked | **Report:** the same analysis as text with links to the code |
| ![Code map](docs/screenshots/map.png) | ![Insights](docs/screenshots/insights.png) |
| **Code map:** every file as an area, shaded by complexity × commits | **Insights:** hot spots, duplicates, panics, hub modules, tests |

## Install

Prebuilt binaries for Windows, Linux and macOS are attached to the
[releases](../../releases). To build from source (Rust 1.95 or newer):

```
cargo install --locked --git https://github.com/HenrikHenneson/RustView rustview
```

or, in a clone, `cargo build --release` (the binary is `target/release/rustview`).

Platform notes:

- **Windows:** the release binary has no console window and can be started by
  double click; started from a terminal it still prints `--help` and logs.
- **Linux:** needs X11 or Wayland with OpenGL. The *Open project…*
  dialog uses the XDG desktop portal (`xdg-desktop-portal` plus a backend such
  as `-gtk` or `-kde`); without it, pass the path on the command line or drop
  the folder onto the window. Building needs `libxkbcommon-dev`,
  `libwayland-dev` and the `libxcb-*` development packages.
- **macOS:** the binaries are not signed; on first start use right click →
  *Open* (or `xattr -d com.apple.quarantine rustview`).
- RustView runs `cargo metadata` to find the packages of a workspace. Without
  a Rust installation (no `cargo` on the `PATH` or in `~/.cargo/bin`) it reads
  the `Cargo.toml` files itself, by Cargo's conventions for libraries,
  binaries and workspace members. The default editor command is VS Code's
  `code`.

## Usage

```
rustview [<cargo project dir | file.rs>] [--select <fn path>] [--editor "<cmd>"]
```

Without a path RustView starts with a project selection screen. Projects can
also be opened with *Open project* in the ribbon (Ctrl+O), from the recent
ones on the *Start page*, or by dropping a folder or `.rs` file onto the window.

The window has a ribbon at the top, a sidebar at the left, the viewport in
the middle and the source code at the right. Each view has its own tab in the
ribbon with its commands; opening the tab opens the view. *Home* has all
views side by side and switches the panels on and off. The search field at
the top right finds every command by name. The sidebar shows the tree of
packages, modules and functions (functions over a limit are marked) and below
it the details of the selected function: its measures against target and
limit, places that can panic, duplicated code, callers and callees.

| keys (Ctrl is ⌘ on macOS) | |
|---|---|
| Ctrl+1 … Ctrl+7 | diagram, threads, call graph, code map, report, maintainability, insights |
| Ctrl+F, Ctrl+E | find a function, open the selected one in the editor |
| Ctrl+B, Ctrl+D, Ctrl+K | sidebar, details, source code on or off |
| F, +, −, 0 | fit, zoom in, zoom out, 100 % |
| E, F5 | expressions, reload |

- `--threads [graph|communication|functions]` starts with the thread overview.
- `--callgraph [module]` starts with the module call graph.
- `--export <dir>` writes SVG and PNG files of the thread graph, the
  communication matrix and the module graph (plus the `--select`ed function
  diagram) without opening a window. In the GUI *Export* does the same for
  the drawing shown (the whole diagram, light colors).
- `--report [FILE]` writes a compact Markdown report of the project (see
  below) to FILE or stdout without opening a window.
- `--maintainability [FILE]` writes the [maintainability](#maintainability)
  findings of the project as Markdown; with `--gate` the exit status is 1 if
  anything is over a limit, with `--format json` it writes every function
  and file with its measures instead. With `--baseline FILE` it compares with
  an [earlier state](#baseline).
- `--insights [FILE]` writes the [insights](#insights) as Markdown, or with
  `--format json` as JSON.
- `--tab report|maintainability|insights|map` starts with that view.
- `--theme light|dark` sets the colors; `--screenshot FILE` writes a picture
  of the window as PNG and quits.
- `--select ec_task::ethercat_task` selects a function after loading
  (full qualified path or any `::`-suffix of it).
- `--editor` defaults to `code --goto {file}:{line}:{col}`.

The window has no system title bar: drag the empty part of the ribbon's tab
row to move it, double-click it to maximize; the window buttons are at its
right end (macOS keeps its own buttons).

Click a function to show its structure diagram and source. In the diagram,
click a node to jump to its code, double-click to open it in the editor, use
the triangle to expand/collapse a structure and ◀ ▶ to switch cases. Clicking a
line in the code panel selects the matching node in the diagram. Drag to move,
Ctrl+wheel to zoom. Files are reloaded on change.

*Expressions* (or `--expressions`) shows the statements of the selected
structure — or of the whole function — as data flow of their expressions:
operands (variables in their wire color, literals) on the left, calls,
methods and operators in between, the result (`let x`, assignment) on the
right. Clicking a part highlights exactly that code.

Data wires connect the place where a local variable gets its value to the
places that use it (hover a wire for the name). Changes (`=`, `+=`, `&mut`,
`push`, ...) are drawn as orange sequence wires; dashed means "a method call on
a `mut` variable that may change it" or "guessed from an unexpanded macro".
A structure that changes a variable is its source afterwards (like a LabVIEW
output tunnel). Variables carried from one loop iteration to the next are
shown as shift registers (⟳ in the loop header, terminals on both borders,
dashed blue loop-back wires); red markers on a structure's border show where
`return`, `break`, `continue` or `?` leave it. With *Automatic* wires large diagrams only show the wires of the
selected or hovered node.

Parallelism: started threads and tasks are recognized by API name
(`thread::spawn`, `thread::Builder` incl. the thread name, `thread::scope`,
tokio/smol/async-std `spawn`, `spawn_blocking`, `block_on`, rayon `par_iter`/
`join`/`scope`, `join!`/`select!`, `future::zip`/`race`). Their closures are
shown as colored lanes; thick teal wires connect the send and receive ends of
channels (std/crossbeam/tokio/async-channel/flume), dotted purple wires show
shared state (`Arc<Mutex/RwLock/Atomic…>`, followed through clones and type
aliases) handed to other lanes.

The *Threads* view (or `--threads`) shows the whole program as a graph: starting
at `main` (choose the binary if there are several) it follows a syntactic call
graph to find which thread runs which code and where threads are started
(also from threads, e.g. one thread per connection), how channels connect them
across function boundaries, and which shared objects several threads use.
Trait impls of a type whose constructor a thread reaches (e.g. `eframe::App`)
count as callbacks on that thread. Thread starts that cannot be reached that
way are listed above the graph. *By function* shows every function that starts
threads with its lanes.

*Matrix* (or `--threads communication`) shows how the threads talk to
each other: a thread × thread matrix (row → column: channel the row sends on,
shared state the row changes, join the column waits on) and the details of a
selected object — message type, capacity, and every send/receive/lock/load/...
site with what it means (blocks, polls, drops when full) and a link to the
code. Channel ends and shared objects are followed through clones, call
arguments, return values and struct fields (`App { cmd_tx }` →
`self.cmd_tx.send(..)` in `App`'s methods).

The *Call graph* view (or `--callgraph [module]`) shows the calls between
modules of a crate, laid out in layers (callers left, callees right; modules
that start threads are marked). Grouping depth is selectable. Double-clicking
a module lists its functions with who calls them and what they call; the
names lead to the function diagrams.

## Report for LLM assistants and new readers

`rustview <project> --report [FILE]` writes what the diagrams show as compact
Markdown — a map to start from when working on unfamiliar code:

- packages, size, entry points
- every thread with where it is started, what it calls and which modules it runs
- channels (message type, capacity, sender and receiver threads) and shared
  state, with each send/receive/lock site grouped by function and what it
  means (blocks, polls, drops when full)
- the module graph of each crate, the largest and most deeply nested functions
  and the most called ones
- a list of names to search for (thread names, channel ends, shared objects,
  message types, key functions) and the limits of the analysis

Every statement carries a `file:line`. The output is deterministic, so it can
be committed or regenerated in a hook. For an AI coding assistant, e.g. in
`CLAUDE.md`:

```
Before larger changes run `rustview . --report target/rustview-report.md`
and read it for the thread model and how the threads communicate.
```

The same report is the *Report* tab of the GUI (`--tab report`): formatted, with every
`file:line` and function name as a link to the code and the diagram, and
*Save…* / *Copy* buttons. On MultiTribDev (89k lines, 16 threads) it is about
25 KB and is generated in a few seconds.

## Maintainability

`rustview <project> --maintainability [FILE]` measures how much of a project
stays within limits that keep code readable and changeable, and lists what
does not — worst first, each with `file:line`. The same text is the
*Maintainability* tab of the GUI, with links to the code and the diagrams
(here RustView on its own source):

![Maintainability view: score, limits and findings](docs/screenshots/maintainability.png)

| measure | target | limit |
|---|---|---|
| function length (lines of the body) | 60 | 120 |
| function complexity | 15 | 30 |
| nesting depth (loops, branches, closures, blocks inside each other) | 4 | 6 |
| parameters (without `self`) | 5 | 7 |
| file length (lines) | 500 | 1000 |
| modules that call each other in a cycle | 0 | 0 |

*Complexity* is counted in the spirit of "cognitive complexity": a flat
sequence of statements is 0 however long it is, the same branches cost more
the deeper they are nested. The numbers can be reproduced by hand:

| construct | cost | what is inside it |
|---|---|---|
| `loop`, `while`, `for`, `match` | 1 + nesting level | one level deeper |
| `if`, `if let` | 1 + nesting level, and 1 for every further `else if` / `else` | one level deeper |
| `let … else` | 1 at any level | one level deeper |
| closure, `async` block | 0 | one level deeper |
| labelled `break 'a` / `continue 'a` | 1 | |
| plain, labelled, `unsafe`, `const` and `try` blocks | 0 | same level |

- A `match` costs 1 plus its level whatever the number of arms, so a lookup
  table written as a `match` is cheap and need not be "simplified". Match
  guards, `?`, `&&` / `||` and `matches!` cost nothing.
- Closures are the rule with the largest effect on GUI code: in
  `ui.horizontal(|ui| { ui.vertical(|ui| { if … }); })` the `if` costs 3. A
  closure is only a level if its body is a block or itself a branch or
  loop (`|| { … }`, `|| if …`, `|| match …`); an expression closure such as
  `|x| x + 1` or `|ui| ui.vertical(…)` is not seen.
- Macros are not expanded. Branches and loops in the arguments of `format!`,
  `print!`/`println!`/`eprint!`/`eprintln!`, `write!`/`writeln!`,
  `format_args!`, `panic!`, `assert!`/`debug_assert!` and their `_eq`/`_ne`
  forms, `vec!`, `dbg!`, `unreachable!`, `todo!`, `unimplemented!`, the log
  macros (`trace!` … `error!`, `log!`) and `t!` are counted:
  `println!("{}", if a { 1 } else { 2 })` is 2. In any other macro they are
  not seen.
- The *nesting depth* counts every structure of the table, blocks included;
  the nesting level of the complexity only what the table says.

*Function length* is the lines from the line of the body's `{` to the line of
its `}`, blank lines and comments included, the signature above not. A `fn`
nested in another one is measured on its own (its branches are not part of
the outer function's complexity), and its lines also count as lines of the
outer function.

All lengths are lines as they are written, so they depend on formatting:
code with long lines gets shorter functions and files than the same code
after `cargo fmt` at the default width. Compare scores only between code
that is formatted alike.

For module cycles the report names the link with the fewest call sites —
usually the cheapest one to remove. A cycle is only reported through calls
whose callee is known: by path, by `self`, or by the receiver's declared
type. A method call on a receiver of unknown type is matched to a project
method only if that is the only one of that name and takes that many
arguments — a guess, since the receiver can as well be a type of a
dependency (`ctx.input(|i| i.viewport())` is egui's `viewport`, not the
project's). Groups of modules that would only be a cycle through such
guessed calls are listed as *possible cycles* to look at; they do not count
for the score or the gate. The call graph and the thread overview show
guessed calls like the others; `callers` / `callees` of the MCP server mark
them.

The score (0–100, grades A–E) is the share of code within the targets: code
between target and limit counts half, code over a limit not at all; code is
weighed by its lines, so one huge function counts as much as the small ones
it could be split into. Functions weigh 60 %, files 20 %, modules outside of
call cycles 20 %.

`--gate` makes it a check for CI: exit status 1 if a function or file is over
a limit or modules form a cycle. RustView checks itself this way in its own
CI. Like everything else the measure is syntactic; test code is not included:
`#[cfg(test)]` items and `#[test]` functions count neither as functions nor
as lines of their file, whether the tests are inline or in a file of their
own.

### Accepted findings

Some findings are deliberate and can only be changed by changing an
interface: a trait method, an FFI or plugin entry point, a numerical kernel
whose signature a specification gives. Such a measure can be *accepted* for
a function, in two ways:

- the matching Clippy lint in `#[allow(..)]` or `#[expect(..)]` on the
  function or on its `impl` / `trait` block — the convention Rust code
  already uses to say "this is on purpose":

  | measure | lint |
  |---|---|
  | parameters | `clippy::too_many_arguments` |
  | function length | `clippy::too_many_lines` |
  | complexity | `clippy::cognitive_complexity` |
  | nesting depth | `clippy::excessive_nesting` |

- without touching the code, in the `Cargo.toml` that is opened
  (`[package…]` or `[workspace.metadata.rustview.maintainability]`):

  ```toml
  [package.metadata.rustview.maintainability]
  accept = ["diffusion::vorlaeufig: parameters", "kernels::*: parameters, lines"]
  limits = { parameters = { target = 6, limit = 8 }, file_lines = { target = 400, limit = 800 } }
  ```

  An `accept` entry is a function path and the measures accepted for it; the
  path matches the end of the function's path, and `*` stands for one
  segment. `limits` sets target and limit of `lines`, `complexity`,
  `nesting`, `parameters` and `file_lines`; the package's settings win over
  the workspace's.

Accepted measures count neither for the score nor for `--gate`, but they do
not disappear: the report lists them under *Accepted* with what accepted
them, and the header gives the score counting them as well. Entries that
cannot be read and `accept` entries that name no function are listed under
*Configuration*.

### JSON

`--maintainability --format json` writes the same analysis for tools and CI:
the RustView version, the limits, the score rounded and unrounded (also
counting accepted findings), every non-test function with path, file, line,
length, complexity, nesting, parameters, level and what is accepted, every
file with its length, and the module cycles. Unlike the Markdown report it
lists the functions within the targets too, so a score can be recomputed or
compared between runs and RustView versions. `format` gives the version of
the layout; within one version fields are only added.

### Baseline

A project that starts out with findings over a limit cannot use `--gate`
right away. A baseline holds the present state and lets the gate fail only
for what gets worse:

```
rustview . --maintainability --format json > baseline.json   # once, commit it
rustview . --maintainability --baseline baseline.json --gate # in CI
```

Reported are functions, files and module cycles over a limit that are new or
have grown since; everything known may stay or shrink. The report ends with
the comparison and the score before and now.

## Insights

`rustview <project> --insights [FILE]`, *Insights* and the *Code map* in the
window, or the MCP tool `insights` answer the question after the score: where
to begin. The findings count neither for the score nor for `--gate`.

| finding | what it says |
|---|---|
| hot spots | complexity of a file × commits that changed it in the year before the latest commit: hard to change *and* changed often |
| files that change together | in at least five commits and half of the commits of the two; marked where neither calls or names the other — a dependency the code does not show |
| duplicated code | the same token sequences in function bodies (at least 70 tokens over 6 lines), whatever the layout, comments and literal values |
| panics and unsafe code | `unwrap`, `expect`, `panic!`, `todo!` per function; `unsafe` blocks without a `// SAFETY:` comment |
| hub modules | called by many modules and calling many: changes spread through them in both directions |
| tests | `#[test]` functions per 1000 lines and package |

The history comes from the local `git log`, renames are followed. Without a
repository the first two are left out. Squashed merges make files look more
coupled than they are, and a shallow clone (as in many CI jobs) shortens the
history; the report says so. Authors are only counted, never named.

These are hints where to look, not verdicts. How much single measures tell is
disputed: in a [study of code written by agents](https://arxiv.org/abs/2606.21804)
the amount of code mattered for follow-up tasks, complexity had no
significant effect; [another one](https://arxiv.org/abs/2601.02200) found that
language models break healthy code less often when refactoring it.

## MCP server and Claude Code plugin

`rustview mcp [project]` runs RustView as an [MCP](https://modelcontextprotocol.io)
server over stdio. It loads the project once, reloads it when a file changes,
and answers single questions in milliseconds:

| tool | answers |
|------|---------|
| `report` | the whole report (see above) |
| `threads` | only the concurrency part: threads, channels, shared state, joins |
| `find` | what a name is: functions with signature, a type's fields and methods, threads, channel ends, shared state |
| `callers` / `callees` | who calls a function / what it calls, with the call lines |
| `threads_of` | which threads run a function |
| `outline` | the nesting of a function with line ranges, thread starts and exits — a 2500-line function in about 3k tokens |
| `maintainability` | score and the functions, files and module cycles over their targets (see above) |
| `insights` | hot spots, files that change together, duplicates, panics, hub modules, tests (see above) |

**Claude Code plugin** (MCP server plus a skill that tells Claude when to use
it; needs `rustview` on the `PATH`, see [Install](#install)):

```
/plugin install rustview --marketplace HenrikHenneson/RustView
```

or in two steps: `/plugin marketplace add HenrikHenneson/RustView`, then
`/plugin install rustview@rustview`.

**Only the MCP server**, in Claude Code or any other MCP client:

```
claude mcp add --transport stdio --scope user rustview -- rustview mcp
```

```json
{ "mcpServers": { "rustview": { "command": "rustview", "args": ["mcp"] } } }
```

The server analyzes the client's working directory; pass a path after `mcp`
to fix it to one project.

## Crates

| crate      | role |
|------------|------|
| `rv-ir`    | backend-independent model (project, modules, functions, spans) |
| `rv-syn`   | frontend: `cargo metadata` + `syn` → `rv-ir` |
| `rv-analysis` | data flow (name resolution, def-use, mutation edges), concurrency (lanes, channels, shared state), program model, report, maintainability, insights and queries |
| `rv-git`   | commit history of a project from `git log` |
| `rv-layout`| diagram geometry (nested frames, both orientations), no GUI dependency |
| `rv-gui`   | egui application |
| `werkbank` | ribbon, tree, command search and icons for egui, shared with other projects |
| `rv-mcp`   | MCP server (`rustview mcp`) |
| `rustview` | binary / CLI |

## Limits

Purely syntactic: macros are not expanded, names and types are not
resolved, `cfg` attributes are not evaluated. Test code (`#[cfg(test)]`,
`#[test]`, `tests/`, benches, examples) is counted, not shown.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option.
