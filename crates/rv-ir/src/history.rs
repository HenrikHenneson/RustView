//! The change history of a project, as far as the analysis needs it. Which
//! version control system it comes from is the business of the reader
//! (`rv-git`).

use crate::FileId;

/// The commits of a period, newest first. Only files of the project count.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct History {
    /// Length of the period in days, counted back from the latest commit.
    pub days: u32,
    pub commits: Vec<Commit>,
    /// The repository holds only part of its history (shallow clone).
    pub shallow: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Commit {
    /// Seconds since 1970.
    pub time: i64,
    pub author: String,
    /// Under the name the files have today; deleted files are left out.
    pub files: Vec<FileChange>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileChange {
    pub file: FileId,
    pub added: u32,
    pub deleted: u32,
}
