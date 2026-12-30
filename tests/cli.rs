//! Runs the real program against temporary Git repositories.
#![cfg(unix)]

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

struct Sandbox {
    root: PathBuf,
}

impl Sandbox {
    /// A remote with one commit whose build script counts its runs in `builds`.
    fn new(test: &str) -> Self {
        let root = std::env::temp_dir().join(format!("git-repo-test-{}-{}", std::process::id(), test));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("remote")).unwrap();
        let sandbox = Self { root };
        let remote = sandbox.path("remote");
        sandbox.git(&remote, &["init", "-q", "-b", "master"]);
        fs::write(remote.join("build.sh"), "#!/bin/sh\necho run >> builds\n").unwrap();
        fs::write(remote.join("run.sh"), "#!/bin/sh\necho \"tool $1\"\n").unwrap();
        fs::write(remote.join(".gitignore"), "builds\n").unwrap();
        sandbox.commit("first");
        sandbox
    }

    fn installed(test: &str) -> Self {
        let sandbox = Self::new(test);
        let url = sandbox.path("remote").display().to_string();
        assert!(sandbox.run(&["tool", &url], "").0);
        sandbox
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.root.join(relative)
    }

    fn command(&self, program: &str) -> Command {
        let mut command = Command::new(program);
        command
            .env("HOME", &self.root)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("TOOLS_BASE_DIR", self.path("tools"))
            .env("TOOLS_BIN_DIR", self.path("bin"))
            .env("GIT_REPO_LOCALE", "en-EN");
        for role in ["AUTHOR", "COMMITTER"] {
            command.env(format!("GIT_{role}_NAME"), "Test").env(format!("GIT_{role}_EMAIL"), "test@example.com");
        }
        command
    }

    fn git(&self, dir: &Path, args: &[&str]) -> String {
        let output = self.command("git").args(args).current_dir(dir).output().unwrap();
        assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
        String::from_utf8_lossy(&output.stdout).trim().to_string()
    }

    /// Commits a file named after the message in the remote.
    fn commit(&self, message: &str) {
        let remote = self.path("remote");
        fs::write(remote.join(message), message).unwrap();
        self.git(&remote, &["add", "-A"]);
        self.git(&remote, &["commit", "-q", "-m", message]);
    }

    /// Runs git-repo; returns whether it succeeded, and everything it printed.
    fn run(&self, args: &[&str], input: &str) -> (bool, String) {
        let mut child = self
            .command(env!("CARGO_BIN_EXE_git-repo"))
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
        let output = child.wait_with_output().unwrap();
        let text = [output.stdout, output.stderr].map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).concat();
        (output.status.success(), text)
    }

    fn builds(&self) -> usize {
        fs::read_to_string(self.path("tools/tool/builds")).unwrap_or_default().lines().count()
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn installs_a_working_command() {
    let s = Sandbox::installed("install");
    let output = s.command(s.path("bin/tool").to_str().unwrap()).arg("hello").output().unwrap();
    assert_eq!(String::from_utf8_lossy(&output.stdout), "tool hello\n");
    assert_eq!(s.builds(), 1);
}

#[test]
fn replaces_a_symlink_without_overwriting_run_sh() {
    let s = Sandbox::installed("symlink");
    let (bin, run) = (s.path("bin/tool"), s.path("tools/tool/run.sh"));
    fs::remove_file(&bin).unwrap();
    std::os::unix::fs::symlink(&run, &bin).unwrap();
    assert!(s.run(&["tool", "unused"], "").0);
    assert!(fs::read_to_string(run).unwrap().contains("echo \"tool"));
}

#[test]
fn update_rebuilds_only_when_the_code_changed() {
    let s = Sandbox::installed("rebuild");
    assert!(s.run(&["-u", "tool"], "").0);
    assert_eq!(s.builds(), 1);

    s.commit("second");
    assert!(s.run(&["-u", "tool", "--no-build"], "").0);
    assert_eq!(s.builds(), 1);
    assert!(s.run(&["-s", "tool"], "").1.contains("build is older"));

    assert!(s.run(&["-u", "tool"], "").0);
    assert_eq!(s.builds(), 2);
    assert!(!s.run(&["-s", "tool"], "").1.contains("build is older"));
}

#[test]
fn update_switches_branch() {
    let s = Sandbox::installed("branch");
    let remote = s.path("remote");
    s.git(&remote, &["switch", "-q", "-c", "next"]);
    s.commit("on-next");
    let (ok, text) = s.run(&["-u", "tool", "-b", "next"], "");
    assert!(ok, "{text}");
    assert!(s.path("tools/tool/on-next").exists());
    assert!(!s.run(&["-u", "tool", "-b", "missing"], "").0);
}

#[test]
fn update_keeps_untracked_and_staged_changes() {
    let s = Sandbox::installed("changes");
    let tool = s.path("tools/tool");
    fs::write(tool.join("staged"), "mine").unwrap();
    s.git(&tool, &["add", "staged"]);
    fs::write(tool.join("untracked"), "mine").unwrap();
    s.commit("second");
    let (ok, text) = s.run(&["-u", "tool"], "");
    assert!(ok, "{text}");
    for file in ["staged", "untracked", "second"] {
        assert!(tool.join(file).exists(), "{file}");
    }
    assert_eq!(s.git(&tool, &["stash", "list"]), "");
}

#[test]
fn failed_pull_restores_local_changes() {
    let s = Sandbox::installed("failed-pull");
    let tool = s.path("tools/tool");
    fs::write(tool.join("first"), "mine").unwrap();
    fs::rename(s.path("remote"), s.path("moved")).unwrap();
    assert!(!s.run(&["-u", "tool"], "").0);
    assert_eq!(fs::read_to_string(tool.join("first")).unwrap(), "mine");
    assert_eq!(s.git(&tool, &["stash", "list"]), "");
}

#[test]
fn conflicting_changes_stay_in_the_stash() {
    let s = Sandbox::installed("conflict");
    let tool = s.path("tools/tool");
    fs::write(tool.join("first"), "mine").unwrap();
    fs::write(s.path("remote/first"), "theirs").unwrap();
    s.commit("second");
    let (ok, text) = s.run(&["-u", "tool"], "");
    assert!(!ok);
    assert!(text.contains("still in the stash"), "{text}");
    assert_ne!(s.git(&tool, &["stash", "list"]), "");
    assert_eq!(s.builds(), 1);
}

#[test]
fn conflict_menu_can_reset_to_remote_and_rebuild() {
    let s = Sandbox::installed("conflict-reset");
    let tool = s.path("tools/tool");
    fs::write(tool.join("first"), "mine").unwrap();
    fs::write(s.path("remote/first"), "theirs").unwrap();
    s.commit("second");
    let (ok, text) = s.run(&["-u", "tool"], "3\n");
    assert!(ok, "{text}");
    assert_eq!(fs::read_to_string(tool.join("first")).unwrap(), "theirs");
    assert_eq!(s.builds(), 2);
}

#[test]
fn force_update_recovers_from_existing_conflicts_without_prompt() {
    let s = Sandbox::installed("force-conflict");
    let tool = s.path("tools/tool");
    fs::write(tool.join("first"), "mine").unwrap();
    fs::write(s.path("remote/first"), "theirs").unwrap();
    s.commit("second");
    // First update with EOF leaves conflicts unresolved in the repo.
    assert!(!s.run(&["-u", "tool"], "").0);
    // Second update with --force resets cleanly to remote and rebuilds.
    let (ok, text) = s.run(&["-u", "tool", "--force"], "");
    assert!(ok, "{text}");
    assert_eq!(fs::read_to_string(tool.join("first")).unwrap(), "theirs");
    assert_eq!(s.builds(), 2);
}

#[test]
fn remove_refuses_paths_and_unknown_projects() {
    let s = Sandbox::installed("remove");
    fs::create_dir_all(s.path("precious")).unwrap();
    fs::write(s.path("bin/other"), "").unwrap();
    let absolute = s.path("precious").display().to_string();
    for name in ["", ".", "..", "../precious", &absolute, "other"] {
        assert!(!s.run(&["-r", name], "yes\n").0, "{name:?}");
    }
    assert!(s.path("precious").exists() && s.path("bin/other").exists() && s.path("tools/tool").exists());

    assert!(s.run(&["-r", "tool"], "no\n").0);
    assert!(s.path("tools/tool").exists());
    assert!(s.run(&["-r", "tool"], "yes\n").0);
    assert!(!s.path("tools/tool").exists() && !s.path("bin/tool").exists());
}

#[test]
fn status_shows_both_directions_and_changes_nothing() {
    let s = Sandbox::installed("status");
    let tool = s.path("tools/tool");
    assert!(s.run(&["--status"], "").1.contains("Up to date."));

    fs::write(tool.join("local"), "").unwrap();
    s.git(&tool, &["add", "local"]);
    s.git(&tool, &["commit", "-q", "-m", "local commit"]);
    fs::write(tool.join("dirty"), "").unwrap();
    (1..=7).for_each(|n| s.commit(&format!("remote-{n}")));
    let head = s.git(&tool, &["rev-parse", "HEAD"]);

    let (ok, summary) = s.run(&["--status"], "");
    assert!(ok);
    for text in ["Commits to pull: 7", "... and 2 more", "Commits to push: 1", "local commit", "local changes: 1"] {
        assert!(summary.contains(text), "{text}: {summary}");
    }
    let (_, full) = s.run(&["--status", "tool"], "");
    assert_eq!(full, summary);
    assert_eq!(s.git(&tool, &["rev-parse", "HEAD"]), head);
}

#[test]
fn status_shows_versions_and_new_changelog_sections() {
    let s = Sandbox::new("changelog");
    let remote = s.path("remote");
    let release = |version: &str, changelog: &str| {
        fs::write(remote.join("CHANGELOG.md"), changelog).unwrap();
        s.commit(version);
        s.git(&remote, &["tag", version]);
    };
    release("v1.0.0", "# Changelog\n\n## 1.0.0\n- old entry\n");
    assert!(s.run(&["tool", &remote.display().to_string()], "").0);
    release("v1.1.0", "# Changelog\n\n## 1.1.0\n- new entry\n\n## 1.0.0\n- old entry\n");

    let (_, summary) = s.run(&["-s"], "");
    assert!(summary.contains("Version: v1.0.0 -> v1.1.0") && !summary.contains("new entry"), "{summary}");
    let (_, full) = s.run(&["-s", "tool"], "");
    assert!(full.contains("    ## 1.1.0\n    - new entry\n") && !full.contains("old entry"), "{full}");
    assert!(full.contains("Commits to pull: 1") && !full.contains("< "), "{full}");

    assert!(s.run(&["-u", "tool"], "").0);
    s.commit("unlisted");
    let (_, text) = s.run(&["-s", "tool"], "");
    assert!(text.contains("unlisted") && !text.contains("Changelog"), "{text}");
}

#[test]
fn status_reports_unreachable_remote_and_missing_upstream() {
    let s = Sandbox::installed("offline");
    fs::rename(s.path("remote"), s.path("moved")).unwrap();
    let (_, text) = s.run(&["-s"], "");
    assert!(text.contains("Could not reach the remote") && !text.contains("Up to date"), "{text}");
    s.git(&s.path("tools/tool"), &["switch", "-q", "-c", "mine"]);
    assert!(s.run(&["-s", "tool"], "").1.contains("does not follow"));
}
