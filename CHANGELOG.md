# Changelog

## 1.21.0 - 2026-12-30

### Added
- `--update` now detects existing, pull, and stash-pop merge conflicts and prompts with resolution options (accept remote, keep local, reset to remote, abort, or resolve manually).
- `--force` (`-f`): forces `--update` to discard local changes and reset cleanly to the remote branch without prompting.

## 1.20.0 - 2026-12-30

### Added
- `--status` shows the local and remote versions and, for one project, the changelog of the new versions instead of the commits to pull.

### Changed
- `--status NAME` lists at most 5 commits per direction, and no longer the changed files.

## 1.19.0 - 2026-12-30

### Added
- `--status [NAME]`: compares the installed projects with their remotes (commits to pull and push, local changes, outdated build).
- `--no-build`: installs or updates without running the build script.
- Help text for every option.

### Changed
- `--update` runs the build script when the code changed since the last recorded build.
- `--version` comes from `Cargo.toml`.

### Fixed
- `--update` ignored `--branch`.
- `--update` did not stash new or staged files, and left the changes in the stash when the pull failed.
- `--remove` accepted empty names and paths, which could delete folders outside the project.
- Installing over a project set up by the Bash version could overwrite its `run.sh`.
