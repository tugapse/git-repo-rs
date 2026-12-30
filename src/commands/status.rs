//! `--status`: what differs between the installed copies and their remotes.
//!
//! Fetches, but never touches the working tree nor the local branches.

use crate::paths::Project;
use crate::{git, i18n, scripts};
use std::path::Path;
use std::thread;

/// Commits listed per direction when showing every project.
const SUMMARY_COMMITS: usize = 5;

#[allow(dead_code)]
fn _t(key: &str) -> &'static str {
    i18n::t(&format!("commands.status.{}", key))
}

#[allow(dead_code)]
fn _tf(key: &str, args: &[(&str, String)]) -> String {
    i18n::tf(&format!("commands.status.{}", key), args)
}

struct Difference {
    upstream: String,
    /// Commits only in the remote, newest first.
    incoming: Vec<String>,
    /// Commits only in the local copy, newest first.
    outgoing: Vec<String>,
    /// `git diff --stat` of what a pull would bring.
    files: String,
}

struct Report {
    name: String,
    branch: String,
    fetched: bool,
    /// None when the branch follows no remote branch.
    difference: Option<Difference>,
    edited_files: Option<usize>,
    build_outdated: bool,
}

/// One project in full, or a summary of all of them.
pub fn run(name: Option<&str>) -> Result<(), String> {
    if let Some(name) = name {
        print_report(&inspect(&Project::installed(name)?), true);
        return Ok(());
    }
    let projects = Project::all();
    if projects.is_empty() {
        println!("{}", _t("status.no_projects_found"));
    }
    // Fetching is mostly waiting for the network: all projects at once.
    let reports: Vec<Report> = thread::scope(|scope| {
        let tasks: Vec<_> = projects.iter().map(|project| scope.spawn(|| inspect(project))).collect();
        tasks.into_iter().filter_map(|task| task.join().ok()).collect()
    });
    for report in &reports {
        print_report(report, false);
    }
    Ok(())
}

fn inspect(project: &Project) -> Report {
    let dir = &project.dir;
    let fetched = git::read(dir, &["fetch", "--quiet"]).is_some();
    Report {
        name: project.name.clone(),
        branch: git::read(dir, &["rev-parse", "--abbrev-ref", "HEAD"]).unwrap_or_default(),
        fetched,
        difference: compare(dir),
        edited_files: git::edited_files(dir),
        build_outdated: scripts::build_is_outdated(project),
    }
}

fn compare(dir: &Path) -> Option<Difference> {
    let upstream = git::read(dir, &["rev-parse", "--abbrev-ref", "@{upstream}"])?;
    let commits = |range: &str| -> Option<Vec<String>> {
        let log = git::read(dir, &["log", "--no-color", "--format=%h %s", range])?;
        Some(log.lines().map(String::from).collect())
    };
    Some(Difference {
        upstream,
        incoming: commits("HEAD..@{upstream}")?,
        outgoing: commits("@{upstream}..HEAD")?,
        files: git::read(dir, &["diff", "--no-color", "--stat", "HEAD...@{upstream}"]).unwrap_or_default(),
    })
}

fn print_report(report: &Report, full: bool) {
    match &report.difference {
        Some(difference) => println!("{} ({} <- {})", report.name, report.branch, difference.upstream),
        None => println!("{} ({})", report.name, report.branch),
    }
    if !report.fetched {
        println!("  {}", _t("warn.fetch_failed"));
    }
    match &report.difference {
        None => println!("  {}", _t("warn.no_upstream")),
        Some(d) if d.incoming.is_empty() && d.outgoing.is_empty() => {
            // Without a fetch this is only what was known before.
            if report.fetched {
                println!("  {}", _t("status.up_to_date"));
            }
        }
        Some(d) => {
            let limit = if full { usize::MAX } else { SUMMARY_COMMITS };
            print_commits("label.to_pull", '<', &d.incoming, limit);
            print_commits("label.to_push", '>', &d.outgoing, limit);
            if full && !d.files.is_empty() {
                println!("  {}", _t("label.incoming_files"));
                d.files.lines().for_each(|line| println!("    {}", line.trim()));
            }
        }
    }
    match report.edited_files {
        None => println!("  {}", _t("warn.local_changes_unknown")),
        Some(0) => {}
        Some(count) => println!("  {}", _tf("status.local_changes", &[("count", count.to_string())])),
    }
    if report.build_outdated {
        println!("  {}", _t("warn.build_outdated"));
    }
}

fn print_commits(label: &str, marker: char, commits: &[String], limit: usize) {
    if commits.is_empty() {
        return;
    }
    println!("  {}", _tf(label, &[("count", commits.len().to_string())]));
    for commit in commits.iter().take(limit) {
        println!("    {marker} {commit}");
    }
    if commits.len() > limit {
        println!("    {}", _tf("status.more_commits", &[("count", (commits.len() - limit).to_string())]));
    }
}
