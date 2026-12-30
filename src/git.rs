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
