//! The history of a project from `git log`. Runs the installed `git`; it
//! only reads, and nothing leaves the machine.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};
use rv_ir::{Commit, FileChange, FileId, History, Project};

/// The period looked at, counted back from the latest commit so that the
/// result depends on the repository only, not on today's date.
pub const DAYS: u32 = 365;

/// The commits of the last [`DAYS`] days that changed files of `project`.
/// An error if there is no `git` or the project is not in a repository.
pub fn history(project: &Project) -> Result<History> {
    let dir = if project.root.is_file() {
        project.root.parent().unwrap_or(Path::new("."))
    } else {
        &project.root
    };
    let top = git(dir, &["rev-parse", "--show-toplevel"])?;
    let top = PathBuf::from(top.trim_end_matches(['\n', '\r']));
    let top = std::fs::canonicalize(&top).unwrap_or(top);
    let shallow = git(dir, &["rev-parse", "--is-shallow-repository"])?.trim() == "true";
    let latest: i64 = git(dir, &["log", "-1", "--no-show-signature", "--format=%ct"])?
        .trim()
        .parse()
        .context("time of the latest commit")?;
    let since = format!("--since=@{}", latest - i64::from(DAYS) * 86_400);
    let args = [
        "log",
        "--no-merges",
        "--no-show-signature",
        "--no-ext-diff",
        "--no-textconv",
        // The paths are compared with those from the top of the repository.
        "--no-relative",
        "--numstat",
        "-M",
        "-z",
        "--format=%x01%ct%x02%aN",
        &since,
        "--",
        ":(top,glob)**/*.rs",
    ];
    let files = project
        .files
        .iter()
        .enumerate()
        .filter_map(|(i, f)| {
            let path = std::fs::canonicalize(&f.path).unwrap_or_else(|_| f.path.clone());
            let relative = path.strip_prefix(&top).ok()?;
            let name = relative.to_string_lossy().replace('\\', "/");
            Some((name, FileId(i as u32)))
        })
        .collect();
    Ok(History {
        days: DAYS,
        commits: parse(&git(dir, &args)?, files),
        shallow,
    })
}

fn git(dir: &Path, args: &[&str]) -> Result<String> {
    let mut command = Command::new("git");
    command
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_OPTIONAL_LOCKS", "0")
        // A partial clone would download what is missing, or ask for a password.
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_TERMINAL_PROMPT", "0");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // The window of RustView has no console; git would open one.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let out = command.output().context("could not run git")?;
    if !out.status.success() {
        bail!("{}", String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Reads `git log --numstat -z` with the header `\x01time\x02author`.
///
/// `names` maps the paths of today to the project's files. The log runs from
/// new to old, so a rename on the way adds the older name for everything
/// that follows.
fn parse(log: &str, mut names: HashMap<String, FileId>) -> Vec<Commit> {
    let mut commits: Vec<Commit> = Vec::new();
    let mut fields = log.split('\0').map(|f| f.trim_start_matches('\n'));
    while let Some(field) = fields.next() {
        if let Some(header) = field.strip_prefix('\u{1}') {
            let (time, author) = header.split_once('\u{2}').unwrap_or((header, ""));
            commits.push(Commit {
                time: time.parse().unwrap_or(0),
                author: author.trim_end().to_string(),
                files: Vec::new(),
            });
            continue;
        }
        let mut parts = field.splitn(3, '\t');
        let (Some(added), Some(deleted), Some(path)) = (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let file = if path.is_empty() {
            // Renamed: the old and the new name follow as fields of their own.
            let (Some(old), Some(new)) = (fields.next(), fields.next()) else {
                break;
            };
            let file = names.remove(new);
            if let Some(file) = file {
                names.insert(old.to_string(), file);
            }
            file
        } else {
            names.get(path).copied()
        };
        if let (Some(file), Some(commit)) = (file, commits.last_mut()) {
            commit.files.push(FileChange {
                file,
                added: added.parse().unwrap_or(0),
                deleted: deleted.parse().unwrap_or(0),
            });
        }
    }
    commits.retain(|c| !c.files.is_empty());
    commits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renames_are_followed_back_in_time() {
        let log = "\u{1}300\u{2}Ada\0\n3\t1\tsrc/new.rs\0\u{1}200\u{2}Bob\0\n5\t5\t\0src/old.rs\0src/new.rs\0\
                   2\t0\tsrc/gone.rs\0\u{1}100\u{2}Ada\0\n10\t0\tsrc/old.rs\0\u{1}50\u{2}Ada\0\n1\t0\tsrc/gone.rs\0";
        let names = HashMap::from([("src/new.rs".to_string(), FileId(7))]);
        let commits = parse(log, names);
        let seen: Vec<_> = commits
            .iter()
            .map(|c| (c.time, c.author.as_str(), c.files[0].added))
            .collect();
        assert_eq!(seen, [(300, "Ada", 3), (200, "Bob", 5), (100, "Ada", 10)]);
        assert!(commits.iter().all(|c| c.files[0].file == FileId(7)));
    }

    /// A repository with the project in the subfolder `sub`, changed twice.
    fn repository(name: &str) -> PathBuf {
        let top = std::env::temp_dir().join(format!("rv-git-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&top);
        std::fs::create_dir_all(top.join("sub")).unwrap();
        run(&top, &["init", "-q"]);
        for text in ["fn a() {}\n", "fn a() {}\nfn b() {}\n"] {
            std::fs::write(top.join("sub/a.rs"), text).unwrap();
            run(&top, &["add", "."]);
            run(&top, &["commit", "-q", "-m", "change"]);
        }
        top
    }

    fn run(dir: &Path, args: &[&str]) {
        let user = ["-c", "user.name=T", "-c", "user.email=t@example.invalid"];
        let sign = ["-c", "commit.gpgsign=false"];
        git(dir, &[&user[..], &sign, args].concat()).unwrap();
    }

    fn project(root: PathBuf) -> Project {
        let mut project = rv_syn::load_str("fn a() {}");
        project.files[0].path = root.join("a.rs");
        project.root = root;
        project
    }

    #[test]
    fn a_subfolder_has_its_history_whatever_the_settings() {
        let top = repository("relative");
        run(&top, &["config", "diff.relative", "true"]);
        let found = history(&project(top.join("sub"))).unwrap();
        assert_eq!(found.commits.len(), 2);
        std::fs::remove_dir_all(top).unwrap();
    }

    #[test]
    fn a_partial_clone_downloads_nothing() {
        let top = repository("partial");
        run(&top, &["config", "uploadpack.allowFilter", "true"]);
        let clone = top.join("clone");
        let url = format!("file://{}", top.display().to_string().replace('\\', "/"));
        let to = clone.display().to_string();
        let filter = ["--filter=blob:none", "--no-checkout"];
        run(
            &top,
            &[&["clone", "-q"][..], &filter, &[&url, &to]].concat(),
        );
        std::fs::create_dir(clone.join("sub")).unwrap();
        std::fs::write(clone.join("sub/a.rs"), "fn a() {}").unwrap();
        let objects = || git(&clone, &["count-objects", "-v"]).unwrap();
        let before = objects();
        // Whether the history can be read depends on the version of git.
        let _ = history(&project(clone.join("sub")));
        assert_eq!(objects(), before);
        std::fs::remove_dir_all(top).unwrap();
    }

    #[test]
    fn a_folder_without_repository_is_an_error() {
        let dir = std::env::temp_dir().join(format!("rv-git-none-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let project = Project {
            root: dir.clone(),
            ..Project::default()
        };
        assert!(history(&project).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
