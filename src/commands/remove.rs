//! `--remove`: deletes a project and its executable.

use crate::paths::Project;
use crate::{i18n, output, scripts};
use std::fs;

#[allow(dead_code)]
fn _t(key: &str) -> &'static str {
    i18n::t(&format!("commands.remove.{}", key))
}

#[allow(dead_code)]
fn _tf(key: &str, args: &[(&str, String)]) -> String {
    i18n::tf(&format!("commands.remove.{}", key), args)
}

pub fn run(name: &str) -> Result<(), String> {
    let project = Project::new(name)?;
    if !project.dir.exists() {
        return Err(_tf("error.not_installed", &[("name", project.name.clone())]));
    }
    println!("{}", _tf("warn.permanent_deletion", &[("path", project.dir.display().to_string())]));
    if !output::confirm(_t("question.are_you_sure")) {
        output::info(_t("status.removal_cancelled"));
        return Ok(());
    }
    delete(&project)?;
    output::info(_t("status.removal_completed"));
    Ok(())
}

/// Deletes the files without asking.
pub fn delete(project: &Project) -> Result<(), String> {
    output::info(&_tf("status.cleanup_starting", &[("name", project.name.clone())]));
    if project.dir.exists() {
        fs::remove_dir_all(&project.dir)
            .map_err(|e| _tf("error.remove_dir_failed", &[("error", e.to_string())]))?;
    }
    scripts::remove_wrapper(project)
}
