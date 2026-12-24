//! The repo, branch and worktree of a directory, read from `.git` without spawning git.

use crate::file_stamp::FileStamp;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// Walks up from `cwd` to the first `.git`: the checkout root and the git dir that entry stands for; `None` for no repo
/// or an unreadable `.git` file.
fn git_entry(cwd: &str) -> Option<(PathBuf, PathBuf)> {
    if !cwd.starts_with('/') {
        return None;
    }
    let mut dir = PathBuf::from(cwd);
    loop {
        let git = dir.join(".git");
        if let Ok(meta) = std::fs::metadata(&git) {
            let mut git_dir = git;
            if !meta.is_dir() {
                let text = std::fs::read_to_string(&git_dir).ok()?;
                let rest = text.strip_prefix("gitdir:")?;
                // `join` keeps an absolute path as it is and resolves a relative one against the worktree dir.
                git_dir = dir.join(rest.trim());
            }
            return Some((dir, git_dir));
        }
        if !dir.pop() {
            return None;
        }
    }
}

/// The `HEAD` file of the repo containing `cwd`.
pub fn head_file(cwd: &str) -> Option<PathBuf> {
    git_entry(cwd).map(|(_, git_dir)| git_dir.join("HEAD"))
}

/// The branch named by a `HEAD` file; `None` for a detached HEAD or an unreadable file.
pub fn branch_in_head(head: &Path) -> Option<String> {
    let content = std::fs::read_to_string(head).ok()?;
    let name = content.trim().strip_prefix("ref: refs/heads/")?;
    (!name.is_empty()).then(|| name.to_string())
}

/// Branch of the repo containing `cwd`; `None` for a detached HEAD, no repo or an unreadable file.
pub fn current(cwd: &str) -> Option<String> {
    head_file(cwd).and_then(|h| branch_in_head(&h))
}

/// Where a session works now.
#[derive(Clone, Debug, PartialEq)]
pub struct WorkPlace {
    /// Checkout root.
    pub root: String,
    pub repo: String,
    /// `None`: detached HEAD.
    pub branch: Option<String>,
    /// `None`: the main checkout.
    pub worktree: Option<String>,
}

impl WorkPlace {
    /// The worktree is named after the branch: the branch, its part after the last `/`, or the branch with `/` as `-`.
    pub fn worktree_repeats_branch(&self) -> bool {
        let (Some(branch), Some(worktree)) = (&self.branch, &self.worktree) else {
            return false;
        };
        worktree == branch
            || branch.rsplit('/').next() == Some(worktree.as_str())
            || *worktree == branch.replace('/', "-")
    }
}

#[derive(Clone)]
struct Cached {
    head: PathBuf,
    stamp: FileStamp,
    /// The git dir the checkouts of one repo share, canonical.
    common: PathBuf,
    place: WorkPlace,
}

/// The name of the folder holding the common `.git`; for a bare repo, the git dir's own name without `.git`.
fn repo_name(common: &Path) -> String {
    let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned());
    match name(common) {
        Some(n) if n == ".git" => common.parent().and_then(name).unwrap_or(n),
        Some(n) => n.strip_suffix(".git").unwrap_or(&n).to_string(),
        None => String::new(),
    }
}

/// Reads repos and branches for a `Store`: per directory it remembers the checkout and re-reads it only when the
/// `FileStamp` of its `HEAD` changes, its `.git` entry is gone or a nearer one appears. A directory with no repo is not
/// cached, so a later `git init` is seen. Counts `HEAD` file reads for tests.
#[derive(Default)]
pub struct GitBranchReader {
    head_reads: usize,
    cache: HashMap<String, Cached>,
}

impl GitBranchReader {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn head_reads(&self) -> usize {
        self.head_reads
    }

    pub fn cached_cwds(&self) -> usize {
        self.cache.len()
    }

    /// The place a session works in, given the directories it went through, most recent first: the newest one that is
    /// in a repo; from a main checkout, the newest worktree of the same repo instead, while one still exists.
    pub fn place(&mut self, dirs: &[String]) -> Option<WorkPlace> {
        let mut dirs = dirs.iter();
        let newest = dirs.by_ref().find_map(|d| self.resolve(d))?;
        if newest.place.worktree.is_some() {
            return Some(newest.place);
        }
        let worktree = dirs.find_map(|d| {
            self.resolve(d)
                .filter(|c| c.place.worktree.is_some() && c.common == newest.common)
        });
        Some(worktree.unwrap_or(newest).place)
    }

    fn resolve(&mut self, cwd: &str) -> Option<Cached> {
        // The nearest `.git` must still be the cached checkout's own: a removed worktree leaves its `HEAD` behind in the
        // main repo, and one re-created at the same path sits below the main checkout cached meanwhile.
        if let Some(c) = self.cache.get(cwd)
            && FileStamp::new(&c.head) == Some(c.stamp)
            && Path::new(cwd).ancestors().find(|d| d.join(".git").exists())
                == Some(Path::new(&c.place.root))
        {
            return Some(c.clone());
        }
        self.cache.remove(cwd);
        let (root, git_dir) = git_entry(cwd)?;
        let head = git_dir.join("HEAD");
        let stamp = FileStamp::new(&head)?;
        self.head_reads += 1;
        let branch = branch_in_head(&head);
        // Only a linked worktree's git dir has `commondir`; a submodule's has none.
        let shared = std::fs::read_to_string(git_dir.join("commondir")).ok();
        let worktree = shared
            .as_ref()
            .and(git_dir.file_name())
            .map(|n| n.to_string_lossy().into_owned());
        let common = match shared {
            Some(s) => git_dir.join(s.trim()),
            None => git_dir,
        };
        let common = std::fs::canonicalize(common).ok()?;
        let c = Cached {
            head,
            stamp,
            place: WorkPlace {
                root: root.to_string_lossy().into_owned(),
                repo: repo_name(&common),
                branch,
                worktree,
            },
            common,
        };
        self.cache.insert(cwd.to_string(), c.clone());
        Some(c)
    }

    pub fn prune(&mut self, keeping: &HashSet<String>) {
        self.cache.retain(|k, _| keeping.contains(k));
    }
}
