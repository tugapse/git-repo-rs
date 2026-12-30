mod changelog;
mod cli;
mod commands;
mod conflict;
mod git;
mod i18n;
mod output;
mod paths;
mod scripts;

use clap::Parser;
use cli::Cli;

#[allow(dead_code)]
fn _t(key: &str) -> &'static str {
    i18n::t(&format!("main.{}", key))
}

#[allow(dead_code)]
fn _tf(key: &str, args: &[(&str, String)]) -> String {
    i18n::tf(&format!("main.{}", key), args)
}

fn run(cli: Cli) -> Result<(), String> {
    if let Some(name) = cli.remove {
        commands::remove::run(&name)
    } else if let Some(name) = cli.update {
        commands::update::run(&name, cli.branch.as_deref(), !cli.no_build, cli.force)
    } else if let Some(name) = cli.status {
        commands::status::run(name.as_deref())
    } else if cli.list {
        commands::list::run()
    } else if let (Some(name), Some(url)) = (&cli.repo_name, &cli.github_url) {
        if cli.reinstall {
            commands::setup::reinstall(name, url, cli.branch.as_deref(), !cli.no_build)
        } else {
            commands::setup::run(name, url, cli.branch.as_deref(), !cli.no_build)
        }
    } else {
        Err(_t("error.invalid_arguments").to_string())
    }
}

fn main() {
    if let Err(message) = run(Cli::parse()) {
        output::error(&message);
        std::process::exit(1);
    }
}
