//! Default mode and `--reinstall`: clone, build and create the executable.

use crate::commands::remove;
use crate::paths::{self, Project};
use crate::{git, i18n, output, scripts};
use std::fs;

#[allow(dead_code)]
fn _t(key: &str) -> &'static str {
    i18n::t(&format!("commands.setup.{}", key))
}

#[allow(dead_code)]
fn _tf(key: &str, args: &[(&str, String)]) -> String {
    i18n::tf(&format!("commands.setup.{}", key), args)
}

pub fn run(name: &str, url: &str, branch: Option<&str>, build: bool) -> Result<(), String> {
    install(&Project::new(name)?, url, branch, build)
}

pub fn reinstall(name: &str, url: &str, branch: Option<&str>, build: bool) -> Result<(), String> {
    let project = Project::new(name)?;
    output::info(&_tf("status.reinstalling", &[("name", project.name.clone())]));
    if !output::confirm(_t("question.reinstall_proceed")) {
        return Ok(());
    }
    remove::delete(&project)?;
    install(&project, url, branch, build)
}

fn install(project: &Project, url: &str, branch: Option<&str>, build: bool) -> Result<(), String> {
    for dir in [paths::base_dir(), paths::bin_dir()] {
        fs::create_dir_all(&dir).map_err(|e| {
            _tf("error.dir_creation_failed", &[("path", dir.display().to_string()), ("error", e.to_string())])
        })?;
    }
    if project.dir.exists() {
        output::warn(_t("warn.repo_already_exists"));
    } else {
        output::info(&_tf("status.cloning_repo", &[("url", url.to_string())]));
        if !git::clone(url, &project.dir, branch) {
            return Err(_t("error.clone_failed").to_string());
        }
    }
    if build {
        scripts::build(project)?;
    }
    scripts::create_wrapper(project)?;
    output::info(_t("status.setup_completed"));
    Ok(())
}
