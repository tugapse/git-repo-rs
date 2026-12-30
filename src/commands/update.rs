//! `--update`: pulls the latest changes and rebuilds when the code changed.

use crate::conflict::{self, ConflictContext, ConflictOutcome};
use crate::paths::Project;
use crate::{git, i18n, output, scripts};
use std::path::Path;

#[allow(dead_code)]
fn _t(key: &str) -> &'static str {
    i18n::t(&format!("commands.update.{}", key))
}

#[allow(dead_code)]
fn _tf(key: &str, args: &[(&str, String)]) -> String {
    i18n::tf(&format!("commands.update.{}", key), args)
}

pub fn run(name: &str, branch: Option<&str>, build: bool, force: bool) -> Result<(), String> {
    let project = Project::installed(name)?;

    if force {
        output::info(_t("status.forcing_update"));
        if !git::reset_to_remote(&project.dir, branch) {
            return Err(_t("error.force_update_failed").to_string());
        }
        return finish_update(&project, build);
    }

    if has_unresolved_conflicts(&project.dir) {
        match conflict::handle_conflicts(&project.dir, ConflictContext::Existing, branch, false) {
            ConflictOutcome::ContinueUpdate => {}
            ConflictOutcome::AlreadySynced => return finish_update(&project, build),
            ConflictOutcome::Aborted => {
                output::info(_t("status.update_aborted"));
                return Ok(());
            }
            ConflictOutcome::ManualRequired | ConflictOutcome::Failed => {
                return Err(_t("error.conflict_unresolved").to_string());
            }
        }
    }

    let stashed = stash_changes(&project.dir)?;
    let pulled = pull(&project.dir, branch);
    if pulled.is_err() {
        if has_unresolved_conflicts(&project.dir) {
            match conflict::handle_conflicts(&project.dir, ConflictContext::Pull, branch, stashed) {
                ConflictOutcome::ContinueUpdate => {}
                ConflictOutcome::AlreadySynced => return finish_update(&project, build),
                ConflictOutcome::Aborted => {
                    output::info(_t("status.update_aborted"));
                    return Ok(());
                }
                ConflictOutcome::ManualRequired | ConflictOutcome::Failed => {
                    return Err(_t("error.conflict_unresolved").to_string());
                }
            }
        } else {
            // Restored even when the pull failed, so that local changes never stay hidden in the stash.
            if stashed {
                let _ = restore_changes(&project.dir);
            }
            return pulled;
        }
    }

    if stashed && !restore_changes(&project.dir) {
        if !git::conflicted_files(&project.dir).is_empty() {
            match conflict::handle_conflicts(&project.dir, ConflictContext::StashPop, branch, true) {
                ConflictOutcome::ContinueUpdate | ConflictOutcome::AlreadySynced => {}
                ConflictOutcome::Aborted => {
                    output::info(_t("status.update_aborted"));
                    return Ok(());
                }
                ConflictOutcome::ManualRequired | ConflictOutcome::Failed => {
                    return Err(_t("error.conflict_unresolved").to_string());
                }
            }
        } else {
            return Err(_t("error.stash_pop_failed").to_string());
        }
    }

    finish_update(&project, build)
}

fn has_unresolved_conflicts(dir: &Path) -> bool {
    !git::conflicted_files(dir).is_empty() || git::is_merge_in_progress(dir)
}

fn finish_update(project: &Project, build: bool) -> Result<(), String> {
    if build {
        scripts::build_if_needed(project)?;
    }
    output::info(_t("status.update_completed"));
    Ok(())
}

fn stash_changes(dir: &Path) -> Result<bool, String> {
    output::info(_t("status.checking_for_changes"));
    if !git::has_changes(dir) {
        return Ok(false);
    }
    output::info(_t("status.stashing_changes"));
    git::stash(dir).map_err(|_| _t("error.stash_failed").to_string())
}

fn restore_changes(dir: &Path) -> bool {
    output::info(_t("status.popping_stashed_changes"));
    let restored = git::run(dir, &["stash", "pop"]);
    if !restored {
        output::warn(_t("warn.changes_kept_in_stash"));
    }
    restored
}

fn pull(dir: &Path, branch: Option<&str>) -> Result<(), String> {
    if let Some(branch) = branch {
        output::info(&_tf("status.switching_branch", &[("branch", branch.to_string())]));
        if !git::run(dir, &["fetch"]) || !git::run(dir, &["switch", branch]) {
            return Err(_tf("error.switch_failed", &[("branch", branch.to_string())]));
        }
    }
    output::info(_t("status.pulling_changes"));
    if !git::run(dir, &["pull"]) {
        return Err(_t("error.git_pull_failed").to_string());
    }
    Ok(())
}
