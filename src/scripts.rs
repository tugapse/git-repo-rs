//! The project's own scripts: build.sh/run.sh on Unix, build.ps1/run.ps1 on Windows.

use crate::paths::Project;
use crate::{git, i18n, output};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

#[allow(dead_code)]
fn _t(key: &str) -> &'static str {
    i18n::t(&format!("scripts.{}", key))
}

#[allow(dead_code)]
fn _tf(key: &str, args: &[(&str, String)]) -> String {
    i18n::tf(&format!("scripts.{}", key), args)
}

#[cfg(unix)]
mod platform {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    pub const BUILD: &str = "build.sh";
    pub const RUN: &str = "run.sh";

    pub fn make_executable(path: &Path) -> io::Result<()> {
        fs::set_permissions(path, fs::Permissions::from_mode(0o755))
    }

    pub fn build_command(script: &Path) -> Command {
        Command::new(script)
    }

    pub fn wrapper(run_script: &Path) -> String {
        format!("#!/bin/bash\n\"{}\" \"$@\"\n", run_script.display())
    }
}

#[cfg(windows)]
mod platform {
    use super::*;

    pub const BUILD: &str = "build.ps1";
    pub const RUN: &str = "run.ps1";

    pub fn make_executable(_path: &Path) -> io::Result<()> {
        Ok(())
    }

    pub fn build_command(script: &Path) -> Command {
        let mut command = Command::new("powershell");
        command.args(["-ExecutionPolicy", "Bypass", "-File"]).arg(script);
        command
    }

    pub fn wrapper(run_script: &Path) -> String {
        format!("@echo off\npowershell -ExecutionPolicy Bypass -File \"{}\" %*\n", run_script.display())
    }
}

/// Holds the commit of the last successful build; inside .git, so it never counts as a change.
fn build_record(project: &Project) -> PathBuf {
    project.dir.join(".git").join("git-repo-build")
}

fn built_commit(project: &Project) -> Option<String> {
    fs::read_to_string(build_record(project)).ok().map(|text| text.trim().to_string())
}

/// True when the last recorded build is of another commit. False when no build was recorded.
pub fn build_is_outdated(project: &Project) -> bool {
    project.dir.join(platform::BUILD).exists()
        && built_commit(project).is_some_and(|commit| Some(commit) != git::head(&project.dir))
}

/// Runs the build script, if the project has one.
pub fn build(project: &Project) -> Result<(), String> {
    let script = project.dir.join(platform::BUILD);
    if !script.exists() {
        return Ok(());
    }
    output::info(&_tf("status.building", &[("script", platform::BUILD.to_string())]));
    platform::make_executable(&script).map_err(|e| io_error(&script, e))?;
    let built = platform::build_command(&script).current_dir(&project.dir).status().is_ok_and(|s| s.success());
    if !built {
        return Err(_t("error.build_script_failed").to_string());
    }
    if let Some(commit) = git::head(&project.dir) {
        let record = build_record(project);
        fs::write(&record, commit).map_err(|e| io_error(&record, e))?;
    }
    Ok(())
}

/// Builds unless the current commit is already the one last built.
pub fn build_if_needed(project: &Project) -> Result<(), String> {
    let built = built_commit(project);
    if built.is_some() && built == git::head(&project.dir) {
        return Ok(());
    }
    build(project)
}

/// Creates the executable that calls the project's run script.
pub fn create_wrapper(project: &Project) -> Result<(), String> {
    let script = project.dir.join(platform::RUN);
    if !script.exists() {
        output::warn(&_tf("warn.no_run_script", &[("script", platform::RUN.to_string())]));
        return Ok(());
    }
    output::info(&_tf("status.linking", &[("script", platform::RUN.to_string())]));
    platform::make_executable(&script).map_err(|e| io_error(&script, e))?;
    // The Bash version installed a symlink to run.sh: writing through it would overwrite run.sh.
    remove_wrapper(project)?;
    let target = &project.executable;
    fs::write(target, platform::wrapper(&script)).map_err(|e| io_error(target, e))?;
    platform::make_executable(target).map_err(|e| io_error(target, e))
}

/// Deletes the executable, a dangling symlink included.
pub fn remove_wrapper(project: &Project) -> Result<(), String> {
    match fs::remove_file(&project.executable) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(io_error(&project.executable, e)),
        _ => Ok(()),
    }
}

fn io_error(path: &Path, error: io::Error) -> String {
    format!("{}: {}", path.display(), error)
}
