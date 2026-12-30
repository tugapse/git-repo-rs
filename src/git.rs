//! Thin layer over the `git` command. Shows no text of its own.

use std::path::Path;
use std::process::{Command, Stdio};

/// Runs git with its output visible to the user; true on success.
pub fn run(dir: &Path, args: &[&str]) -> bool {
    Command::new("git").args(args).current_dir(dir).status().is_ok_and(|status| status.success())
}

/// Runs git silently and returns its trimmed output, or None when it fails.
pub fn read(dir: &Path, args: &[&str]) -> Option<String> {
    let output = Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    output.status.success().then(|| String::from_utf8_lossy(&output.stdout).trim().to_string())
}

pub fn clone(url: &str, dir: &Path, branch: Option<&str>) -> bool {
    let mut command = Command::new("git");
    command.arg("clone");
    if let Some(branch) = branch {
        command.args(["--branch", branch]);
    }
    command.arg("--").arg(url).arg(dir);
    command.status().is_ok_and(|status| status.success())
}

/// The latest tag that `revision` contains.
pub fn latest_tag(dir: &Path, revision: &str) -> Option<String> {
    read(dir, &["describe", "--tags", "--abbrev=0", revision])
}

pub fn head(dir: &Path) -> Option<String> {
    read(dir, &["rev-parse", "HEAD"])
}

/// True when git would find anything to stash.
pub fn has_changes(dir: &Path) -> bool {
    read(dir, &["status", "--porcelain"]).is_none_or(|out| !out.is_empty())
}

/// Number of modified, staged and untracked files. Changes of permissions alone do not count:
/// installing makes the project's scripts executable.
pub fn edited_files(dir: &Path) -> Option<usize> {
    read(dir, &["-c", "core.fileMode=false", "status", "--porcelain"]).map(|out| out.lines().count())
}

/// Stashes every local change, untracked files included. Ok(true) when a stash was created:
/// git also succeeds when it had nothing to save, and popping then would restore an older stash.
pub fn stash(dir: &Path) -> Result<bool, ()> {
    let top = || read(dir, &["rev-parse", "--quiet", "--verify", "refs/stash"]);
    let before = top();
    if !run(dir, &["stash", "push", "--include-untracked", "-m", "git-repo update"]) {
        return Err(());
    }
    Ok(top() != before)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckoutSide {
    Ours,
    Theirs,
}

impl CheckoutSide {
    fn flag(self) -> &'static str {
        match self {
            CheckoutSide::Ours => "--ours",
            CheckoutSide::Theirs => "--theirs",
        }
    }
}

/// Lists paths currently in an unmerged (conflicted) state.
pub fn conflicted_files(dir: &Path) -> Vec<String> {
    let Some(out) = read(dir, &["diff", "--name-only", "--diff-filter=U"]) else {
        return Vec::new();
    };
    out.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(String::from)
        .collect()
}

pub fn is_merge_in_progress(dir: &Path) -> bool {
    read(dir, &["rev-parse", "--quiet", "--verify", "MERGE_HEAD"]).is_some()
}

/// Resolves conflicted files by choosing one side (`--ours` or `--theirs`).
/// When `commit_merge` is true (an active merge/pull), stages and finishes the merge commit.
/// Otherwise (e.g. a stash pop conflict), clears the unmerged index entries while keeping the files.
pub fn resolve_files_with_side(
    dir: &Path,
    files: &[String],
    side: CheckoutSide,
    commit_merge: bool,
) -> bool {
    if files.is_empty() {
        return true;
    }

    let mut checkout_args: Vec<&str> = vec!["checkout", side.flag(), "--"];
    checkout_args.extend(files.iter().map(String::as_str));
    if !run(dir, &checkout_args) {
        return false;
    }

    if commit_merge {
        let mut add_args: Vec<&str> = vec!["add", "--"];
        add_args.extend(files.iter().map(String::as_str));
        run(dir, &add_args) && run(dir, &["commit", "--no-edit"])
    } else {
        let mut reset_args: Vec<&str> = vec!["reset", "HEAD", "--"];
        reset_args.extend(files.iter().map(String::as_str));
        run(dir, &reset_args)
    }
}

/// Aborts any active merge, fetches from remote, and hard-resets to the target remote branch.
pub fn reset_to_remote(dir: &Path, branch: Option<&str>) -> bool {
    if is_merge_in_progress(dir) {
        let _ = run(dir, &["merge", "--abort"]);
    }

    if !run(dir, &["fetch"]) {
        return false;
    }

    if let Some(branch) = branch {
        if !run(dir, &["switch", "--force", branch]) {
            return false;
        }
    }

    if let Some(upstream) = read(
        dir,
        &["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"],
    ) {
        if !upstream.is_empty() {
            return run(dir, &["reset", "--hard", &upstream]);
        }
    }

    run(dir, &["reset", "--hard", "HEAD"]) && run(dir, &["pull"])
}

pub fn abort_merge(dir: &Path) -> bool {
    run(dir, &["merge", "--abort"])
}

pub fn reset_hard_head(dir: &Path) -> bool {
    run(dir, &["reset", "--hard", "HEAD"])
}

pub fn reset_merge(dir: &Path) -> bool {
    run(dir, &["reset", "--merge"])
}
