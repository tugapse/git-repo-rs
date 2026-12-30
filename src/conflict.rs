//! Interactive merge-conflict resolution during `--update`.

use crate::git::{self, CheckoutSide};
use crate::{i18n, output};
use std::io::{self, BufRead, Write};
use std::path::Path;

#[allow(dead_code)]
fn _t(key: &str) -> &'static str {
    i18n::t(&format!("conflict.{}", key))
}

#[allow(dead_code)]
fn _tf(key: &str, args: &[(&str, String)]) -> String {
    i18n::tf(&format!("conflict.{}", key), args)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictContext {
    Existing,
    Pull,
    StashPop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictAction {
    AcceptRemote,
    KeepLocal,
    ResetToRemote,
    Abort,
    ResolveManually,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictOutcome {
    ContinueUpdate,
    AlreadySynced,
    Aborted,
    ManualRequired,
    Failed,
}

pub fn parse_choice(input: &str) -> Option<ConflictAction> {
    match input.trim() {
        "1" => Some(ConflictAction::AcceptRemote),
        "2" => Some(ConflictAction::KeepLocal),
        "3" => Some(ConflictAction::ResetToRemote),
        "4" => Some(ConflictAction::Abort),
        "5" => Some(ConflictAction::ResolveManually),
        _ => None,
    }
}

pub fn prompt_conflict_action<R: BufRead, W: Write>(
    reader: &mut R,
    writer: &mut W,
) -> ConflictAction {
    let _ = writeln!(writer);
    let _ = writeln!(writer, "{}", _t("title.choose_action"));
    let _ = writeln!(writer, "  1) {}", _t("option.accept_remote"));
    let _ = writeln!(writer, "  2) {}", _t("option.keep_local"));
    let _ = writeln!(writer, "  3) {}", _t("option.reset_to_remote"));
    let _ = writeln!(writer, "  4) {}", _t("option.abort"));
    let _ = writeln!(writer, "  5) {}", _t("option.resolve_manually"));

    loop {
        let _ = write!(writer, "{} ", _t("question.select_option"));
        let _ = writer.flush();

        let mut input = String::new();
        match reader.read_line(&mut input) {
            Ok(0) | Err(_) => return ConflictAction::ResolveManually,
            Ok(_) => {
                if let Some(action) = parse_choice(&input) {
                    return action;
                }
                let _ = writeln!(writer, "{}", _t("warn.invalid_option"));
            }
        }
    }
}

pub fn handle_conflicts(
    project_dir: &Path,
    context: ConflictContext,
    branch: Option<&str>,
    stashed_in_run: bool,
) -> ConflictOutcome {
    let files = git::conflicted_files(project_dir);
    let merge_in_progress = git::is_merge_in_progress(project_dir);

    match context {
        ConflictContext::Existing => output::warn(_t("warn.existing_conflicts")),
        ConflictContext::Pull => output::warn(_t("warn.pull_conflicts")),
        ConflictContext::StashPop => output::warn(_t("warn.stash_pop_conflicts")),
    }

    if !files.is_empty() {
        println!("{}", _t("label.conflicted_files"));
        for file in &files {
            println!(" - {}", file);
        }
    }

    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut reader = stdin.lock();
    let mut writer = stdout.lock();
    let action = prompt_conflict_action(&mut reader, &mut writer);

    apply_action(
        project_dir,
        context,
        action,
        &files,
        merge_in_progress,
        branch,
        stashed_in_run,
    )
}

pub fn apply_action(
    project_dir: &Path,
    context: ConflictContext,
    action: ConflictAction,
    files: &[String],
    merge_in_progress: bool,
    branch: Option<&str>,
    stashed_in_run: bool,
) -> ConflictOutcome {
    match action {
        ConflictAction::AcceptRemote => {
            // During a merge/pull, `--theirs` is the remote branch.
            // During a stash pop (or unmerged index without MERGE_HEAD), `--ours` is HEAD (remote).
            let (side, commit_merge) = match context {
                ConflictContext::Pull => (CheckoutSide::Theirs, true),
                ConflictContext::StashPop => (CheckoutSide::Ours, false),
                ConflictContext::Existing => {
                    if merge_in_progress {
                        (CheckoutSide::Theirs, true)
                    } else {
                        (CheckoutSide::Ours, false)
                    }
                }
            };

            output::info(_t("status.applying_remote"));
            if git::resolve_files_with_side(project_dir, files, side, commit_merge)
                && git::conflicted_files(project_dir).is_empty()
            {
                if matches!(context, ConflictContext::StashPop) {
                    output::info(_t("status.stash_kept"));
                }
                ConflictOutcome::ContinueUpdate
            } else {
                output::warn(_t("warn.resolution_failed"));
                ConflictOutcome::Failed
            }
        }
        ConflictAction::KeepLocal => {
            let (side, commit_merge) = match context {
                ConflictContext::Pull => (CheckoutSide::Ours, true),
                ConflictContext::StashPop => (CheckoutSide::Theirs, false),
                ConflictContext::Existing => {
                    if merge_in_progress {
                        (CheckoutSide::Ours, true)
                    } else {
                        (CheckoutSide::Theirs, false)
                    }
                }
            };

            output::info(_t("status.keeping_local"));
            if git::resolve_files_with_side(project_dir, files, side, commit_merge)
                && git::conflicted_files(project_dir).is_empty()
            {
                ConflictOutcome::ContinueUpdate
            } else {
                output::warn(_t("warn.resolution_failed"));
                ConflictOutcome::Failed
            }
        }
        ConflictAction::ResetToRemote => {
            output::info(_t("status.resetting_to_remote"));
            let ok = match context {
                ConflictContext::StashPop => git::reset_hard_head(project_dir),
                ConflictContext::Pull | ConflictContext::Existing => {
                    git::reset_to_remote(project_dir, branch)
                }
            };
            if ok {
                if stashed_in_run {
                    output::info(_t("status.stash_kept"));
                }
                ConflictOutcome::AlreadySynced
            } else {
                output::warn(_t("warn.reset_failed"));
                ConflictOutcome::Failed
            }
        }
        ConflictAction::Abort => {
            output::info(_t("status.aborting"));
            let ok = match context {
                ConflictContext::Pull => {
                    let aborted = if merge_in_progress {
                        git::abort_merge(project_dir)
                    } else {
                        git::reset_merge(project_dir)
                    };
                    if aborted && stashed_in_run {
                        let _ = git::run(project_dir, &["stash", "pop"]);
                    }
                    aborted
                }
                ConflictContext::StashPop => {
                    let undone = git::reset_hard_head(project_dir);
                    if undone {
                        output::info(_t("status.stash_kept"));
                    }
                    undone
                }
                ConflictContext::Existing => {
                    if merge_in_progress {
                        git::abort_merge(project_dir)
                    } else {
                        git::reset_merge(project_dir)
                    }
                }
            };

            if ok {
                output::info(_t("status.aborted"));
                ConflictOutcome::Aborted
            } else {
                output::warn(_t("warn.abort_failed"));
                ConflictOutcome::Failed
            }
        }
        ConflictAction::ResolveManually => {
            output::info(&_tf(
                "status.manual_resolution_hint",
                &[("path", project_dir.display().to_string())],
            ));
            ConflictOutcome::ManualRequired
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::io::Cursor;
    use std::path::PathBuf;
    use std::process::Command;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TempDir {
        path: PathBuf,
    }

    impl TempDir {
        fn new(prefix: &str) -> Self {
            let id = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "git_repo_rs_test_{}_{}_{}",
                prefix,
                std::process::id(),
                id
            ));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Self { path }
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    fn git_cmd(dir: &Path, args: &[&str]) -> bool {
        Command::new("git")
            .args(args)
            .current_dir(dir)
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "test@example.com")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "test@example.com")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    fn setup_remote_and_local(prefix: &str) -> (TempDir, PathBuf, PathBuf) {
        let root = TempDir::new(prefix);
        let remote = root.path.join("remote.git");
        let seed = root.path.join("seed");
        let local = root.path.join("local");

        fs::create_dir_all(&remote).unwrap();
        assert!(git_cmd(&remote, &["init", "--bare"]));

        fs::create_dir_all(&seed).unwrap();
        assert!(git_cmd(&seed, &["init"]));
        assert!(git_cmd(&seed, &["checkout", "-b", "main"]));
        fs::write(seed.join("file.txt"), "base\n").unwrap();
        assert!(git_cmd(&seed, &["add", "file.txt"]));
        assert!(git_cmd(&seed, &["commit", "-m", "init"]));
        assert!(git_cmd(
            &seed,
            &["remote", "add", "origin", remote.to_str().unwrap()]
        ));
        assert!(git_cmd(&seed, &["push", "-u", "origin", "main"]));
        assert!(git_cmd(&remote, &["symbolic-ref", "HEAD", "refs/heads/main"]));

        assert!(git_cmd(
            &root.path,
            &["clone", remote.to_str().unwrap(), local.to_str().unwrap()]
        ));
        assert!(git_cmd(&local, &["config", "pull.rebase", "false"]));

        (root, seed, local)
    }

    fn create_stash_pop_conflict(seed: &Path, local: &Path) {
        fs::write(seed.join("file.txt"), "remote version\n").unwrap();
        assert!(git_cmd(seed, &["commit", "-am", "remote change"]));
        assert!(git_cmd(seed, &["push"]));

        fs::write(local.join("file.txt"), "local version\n").unwrap();
        assert!(git_cmd(local, &["stash", "push", "-m", "auto"]));
        assert!(git_cmd(local, &["pull"]));
        let _ = git_cmd(local, &["stash", "pop"]);
    }

    fn create_pull_conflict(seed: &Path, local: &Path) {
        fs::write(seed.join("file.txt"), "remote version\n").unwrap();
        assert!(git_cmd(seed, &["commit", "-am", "remote change"]));
        assert!(git_cmd(seed, &["push"]));

        fs::write(local.join("file.txt"), "local version\n").unwrap();
        assert!(git_cmd(local, &["commit", "-am", "local change"]));
        let _ = git_cmd(local, &["pull"]);
    }

    #[test]
    fn parses_menu_choices() {
        assert_eq!(parse_choice("1"), Some(ConflictAction::AcceptRemote));
        assert_eq!(parse_choice(" 2\n"), Some(ConflictAction::KeepLocal));
        assert_eq!(parse_choice("3"), Some(ConflictAction::ResetToRemote));
        assert_eq!(parse_choice("4"), Some(ConflictAction::Abort));
        assert_eq!(parse_choice("5"), Some(ConflictAction::ResolveManually));
        assert_eq!(parse_choice("9"), None);
        assert_eq!(parse_choice(""), None);
    }

    #[test]
    fn prompt_retries_on_invalid_and_handles_eof() {
        let mut input = Cursor::new(b"invalid\n2\n");
        let mut out = Vec::new();
        assert_eq!(
            prompt_conflict_action(&mut input, &mut out),
            ConflictAction::KeepLocal
        );

        let mut eof = Cursor::new(b"");
        let mut out2 = Vec::new();
        assert_eq!(
            prompt_conflict_action(&mut eof, &mut out2),
            ConflictAction::ResolveManually
        );
    }

    #[test]
    fn resolves_stash_pop_conflict_accept_remote() {
        let (_root, seed, local) = setup_remote_and_local("stash_remote");
        create_stash_pop_conflict(&seed, &local);

        let files = git::conflicted_files(&local);
        assert_eq!(files, vec!["file.txt".to_string()]);
        assert!(!git::is_merge_in_progress(&local));

        let outcome = apply_action(
            &local,
            ConflictContext::StashPop,
            ConflictAction::AcceptRemote,
            &files,
            false,
            None,
            true,
        );
        assert_eq!(outcome, ConflictOutcome::ContinueUpdate);
        assert!(git::conflicted_files(&local).is_empty());
        assert_eq!(
            fs::read_to_string(local.join("file.txt")).unwrap(),
            "remote version\n"
        );
    }

    #[test]
    fn resolves_stash_pop_conflict_keep_local() {
        let (_root, seed, local) = setup_remote_and_local("stash_local");
        create_stash_pop_conflict(&seed, &local);

        let files = git::conflicted_files(&local);
        assert_eq!(files, vec!["file.txt".to_string()]);

        let outcome = apply_action(
            &local,
            ConflictContext::StashPop,
            ConflictAction::KeepLocal,
            &files,
            false,
            None,
            true,
        );
        assert_eq!(outcome, ConflictOutcome::ContinueUpdate);
        assert!(git::conflicted_files(&local).is_empty());
        assert_eq!(
            fs::read_to_string(local.join("file.txt")).unwrap(),
            "local version\n"
        );
    }

    #[test]
    fn resolves_existing_unmerged_conflict_via_reset_to_remote() {
        let (_root, seed, local) = setup_remote_and_local("existing_reset");
        create_stash_pop_conflict(&seed, &local);

        let files = git::conflicted_files(&local);
        assert_eq!(files, vec!["file.txt".to_string()]);

        let outcome = apply_action(
            &local,
            ConflictContext::Existing,
            ConflictAction::ResetToRemote,
            &files,
            false,
            None,
            false,
        );
        assert_eq!(outcome, ConflictOutcome::AlreadySynced);
        assert!(git::conflicted_files(&local).is_empty());
        assert_eq!(
            fs::read_to_string(local.join("file.txt")).unwrap(),
            "remote version\n"
        );
    }

    #[test]
    fn resolves_pull_conflict_accept_remote() {
        let (_root, seed, local) = setup_remote_and_local("pull_remote");
        create_pull_conflict(&seed, &local);

        let files = git::conflicted_files(&local);
        assert_eq!(files, vec!["file.txt".to_string()]);
        assert!(git::is_merge_in_progress(&local));

        let outcome = apply_action(
            &local,
            ConflictContext::Pull,
            ConflictAction::AcceptRemote,
            &files,
            true,
            None,
            false,
        );
        assert_eq!(outcome, ConflictOutcome::ContinueUpdate);
        assert!(git::conflicted_files(&local).is_empty());
        assert!(!git::is_merge_in_progress(&local));
        assert_eq!(
            fs::read_to_string(local.join("file.txt")).unwrap(),
            "remote version\n"
        );
    }

    #[test]
    fn resolves_pull_conflict_keep_local_and_abort() {
        let (_root, seed, local) = setup_remote_and_local("pull_local");
        create_pull_conflict(&seed, &local);
        let files = git::conflicted_files(&local);
        let outcome = apply_action(
            &local,
            ConflictContext::Pull,
            ConflictAction::KeepLocal,
            &files,
            true,
            None,
            false,
        );
        assert_eq!(outcome, ConflictOutcome::ContinueUpdate);
        assert!(git::conflicted_files(&local).is_empty());
        assert!(!git::is_merge_in_progress(&local));
        assert_eq!(
            fs::read_to_string(local.join("file.txt")).unwrap(),
            "local version\n"
        );

        let (_root2, seed2, local2) = setup_remote_and_local("pull_abort");
        create_pull_conflict(&seed2, &local2);
        let files2 = git::conflicted_files(&local2);
        let outcome2 = apply_action(
            &local2,
            ConflictContext::Pull,
            ConflictAction::Abort,
            &files2,
            true,
            None,
            false,
        );
        assert_eq!(outcome2, ConflictOutcome::Aborted);
        assert!(git::conflicted_files(&local2).is_empty());
        assert!(!git::is_merge_in_progress(&local2));
        assert_eq!(
            fs::read_to_string(local2.join("file.txt")).unwrap(),
            "local version\n"
        );
    }

    #[test]
    fn force_reset_recovers_from_unmerged_conflicts() {
        let (_root, seed, local) = setup_remote_and_local("force_reset");
        create_stash_pop_conflict(&seed, &local);
        assert!(!git::conflicted_files(&local).is_empty());

        assert!(git::reset_to_remote(&local, None));
        assert!(git::conflicted_files(&local).is_empty());
        assert!(!git::is_merge_in_progress(&local));
        assert_eq!(
            fs::read_to_string(local.join("file.txt")).unwrap(),
            "remote version\n"
        );
    }
}
