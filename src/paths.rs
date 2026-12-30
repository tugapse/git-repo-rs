//! Where the projects and their executables live.

use crate::i18n;
use std::env;
use std::fs;
use std::path::{Component, Path, PathBuf};

#[allow(dead_code)]
fn _t(key: &str) -> &'static str {
    i18n::t(&format!("paths.{}", key))
}

#[allow(dead_code)]
fn _tf(key: &str, args: &[(&str, String)]) -> String {
    i18n::tf(&format!("paths.{}", key), args)
}

fn dir_from_env(variable: &str, default: &[&str]) -> PathBuf {
    if let Some(dir) = env::var_os(variable) {
        return PathBuf::from(dir);
    }
    let home = env::var_os("HOME").or_else(|| env::var_os("USERPROFILE")).unwrap_or_else(|| ".".into());
    default.iter().fold(PathBuf::from(home), |path, part| path.join(part))
}

pub fn base_dir() -> PathBuf {
    dir_from_env("TOOLS_BASE_DIR", &[".local", "share", "tools"])
}

pub fn bin_dir() -> PathBuf {
    dir_from_env("TOOLS_BIN_DIR", &[".local", "bin"])
}

/// The paths of one managed project.
pub struct Project {
    pub name: String,
    pub dir: PathBuf,
    /// The executable wrapper in the bin directory.
    pub executable: PathBuf,
}

impl Project {
    /// Fails unless `name` is a plain folder name, so that no path outside the base directory
    /// (nor the base directory itself) can be updated or deleted.
    pub fn new(name: &str) -> Result<Self, String> {
        if !is_plain_name(name) {
            return Err(_tf("error.invalid_name", &[("name", name.to_string())]));
        }
        let file = if cfg!(windows) { format!("{}.bat", name) } else { name.to_string() };
        Ok(Self { name: name.to_string(), dir: base_dir().join(name), executable: bin_dir().join(file) })
    }

    /// A project that must already be installed as a Git repository.
    pub fn installed(name: &str) -> Result<Self, String> {
        let project = Self::new(name)?;
        if !project.dir.exists() {
            return Err(_t("error.project_dir_missing").to_string());
        }
        if !is_repository(&project.dir) {
            return Err(_t("error.not_git_repository").to_string());
        }
        Ok(project)
    }

    /// Every installed project, sorted by name.
    pub fn all() -> Vec<Self> {
        let Ok(entries) = fs::read_dir(base_dir()) else { return Vec::new() };
        let mut projects: Vec<Self> = entries
            .flatten()
            .filter(|entry| is_repository(&entry.path()))
            .filter_map(|entry| Self::new(&entry.file_name().to_string_lossy()).ok())
            .collect();
        projects.sort_by(|a, b| a.name.cmp(&b.name));
        projects
    }
}

fn is_repository(dir: &Path) -> bool {
    dir.join(".git").exists()
}

fn is_plain_name(name: &str) -> bool {
    let mut parts = Path::new(name).components();
    let single = matches!((parts.next(), parts.next()), (Some(Component::Normal(part)), None) if part == name);
    single && !name.contains(['/', '\\', ':']) && !name.trim().is_empty()
}

#[cfg(test)]
mod tests {
    use super::is_plain_name;

    #[test]
    fn accepts_folder_names() {
        for name in ["ai", "git-repo", "my.tool", ".hidden"] {
            assert!(is_plain_name(name), "{name}");
        }
    }

    #[test]
    fn rejects_anything_that_is_a_path() {
        for name in ["", " ", ".", "..", "/", "/home/user", "../other", "a/b", "a/", "a\\b", "C:"] {
            assert!(!is_plain_name(name), "{name:?}");
        }
    }
}
