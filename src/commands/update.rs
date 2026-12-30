//! `--update`: pulls the latest changes and rebuilds when the code changed.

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

pub fn run(name: &str, branch: Option<&str>, build: bool) -> Result<(), String> {
    let project = Project::installed(name)?;
    let stashed = stash_changes(&project.dir)?;
    let pulled = pull(&project.dir, branch);
    // Restored even when the pull failed, so that local changes never stay hidden in the stash.
    let restored = !stashed || restore_changes(&project.dir);
    pulled?;
    if !restored {
        return Err(_t("error.stash_pop_failed").to_string());
    }
    if build {
        scripts::build_if_needed(&project)?;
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
