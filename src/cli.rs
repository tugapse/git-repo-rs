//! Command-line arguments.

use crate::i18n;
use clap::Parser;

#[allow(dead_code)]
fn _t(key: &str) -> &'static str {
    i18n::t(&format!("cli.{}", key))
}

#[allow(dead_code)]
fn _tf(key: &str, args: &[(&str, String)]) -> String {
    i18n::tf(&format!("cli.{}", key), args)
}

#[derive(Parser, Debug)]
#[command(author, version, about = _t("help.about"))]
pub struct Cli {
    #[arg(short, long, value_name = "NAME", group = "mode", help = _t("help.remove"))]
    pub remove: Option<String>,

    #[arg(short, long, value_name = "NAME", group = "mode", help = _t("help.update"))]
    pub update: Option<String>,

    #[arg(short, long, value_name = "NAME", num_args = 0..=1, group = "mode", help = _t("help.status"))]
    pub status: Option<Option<String>>,

    #[arg(short, long, group = "mode", help = _t("help.list"))]
    pub list: bool,

    #[arg(long, group = "mode", help = _t("help.reinstall"))]
    pub reinstall: bool,

    #[arg(short, long, help = _t("help.branch"))]
    pub branch: Option<String>,

    #[arg(long, help = _t("help.no_build"))]
    pub no_build: bool,

    #[arg(short, long, help = _t("help.force"))]
    pub force: bool,

    #[arg(help = _t("help.repo_name"))]
    pub repo_name: Option<String>,

    #[arg(help = _t("help.github_url"))]
    pub github_url: Option<String>,
}
