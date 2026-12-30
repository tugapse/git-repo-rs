//! `--list`: the installed projects.

use crate::i18n;
use crate::paths::Project;

#[allow(dead_code)]
fn _t(key: &str) -> &'static str {
    i18n::t(&format!("commands.list.{}", key))
}

#[allow(dead_code)]
fn _tf(key: &str, args: &[(&str, String)]) -> String {
    i18n::tf(&format!("commands.list.{}", key), args)
}

pub fn run() -> Result<(), String> {
    let line = "-".repeat(41);
    let projects = Project::all();
    println!("{line}\n{}\n{line}", _t("label.managed_projects"));
    if projects.is_empty() {
        println!("{}", _t("status.no_projects_found"));
        return Ok(());
    }
    for project in &projects {
        println!(" - {}", project.name);
    }
    println!("{line}\n{}", _tf("status.total_projects_found", &[("count", projects.len().to_string())]));
    Ok(())
}
