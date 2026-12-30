# git-repo

A command-line tool to automate the setup, update, and removal of Git projects, especially command-line tools distributed via Git.

## Description

This tool simplifies the management of Git repositories that you want to use as command-line tools. It clones them into a centralized directory, runs their build scripts, and creates an executable wrapper in a common `bin` directory, making them available in your shell. It works on both Unix-like systems (using `build.sh`/`run.sh`) and Windows (using `build.ps1`/`run.ps1`).

## Installation

To install `git-repo`, you first need to have the Rust toolchain installed.

1.  Clone this repository:
    ```sh
    git clone <this-repo-url>
    cd git-repo
    ```

2.  Build and install the binary:
    ```sh
    cargo install --path .
    ```
    This will place the `git-repo` executable in your Cargo bin directory (e.g., `~/.cargo/bin`), which should be in your system's `PATH`.

## Usage

### Installing a New Tool

To clone and set up a new tool from a GitHub repository:

```sh
git-repo <local_name> <github_url>
```

-   `<local_name>`: The name you want to use for the command (e.g., `my-cool-tool`).
-   `<github_url>`: The full URL to the Git repository.

**Example:**
```sh
git-repo awesome-tool https://github.com/user/awesome-tool.git
```
This will make `awesome-tool` available as a command.

### Installing from a Specific Branch

Use the `--branch` flag to specify a branch to clone from:

```sh
git-repo awesome-tool https://github.com/user/awesome-tool.git --branch develop
```

### Listing Installed Tools

To see all the tools currently managed by `git-repo`:

```sh
git-repo --list
```

### Comparing with the Remote

To see what differs between the installed copies and their remotes:

```sh
git-repo --status                # summary of every tool
git-repo --status <local_name>   # one tool, with the changelog of its new versions
```

It shows the local and remote versions (the latest Git tags), the commits to pull and to push (the latest 5 of each), how many files have local changes, and whether the last recorded build is older than the code. For one tool, the commits to pull are replaced by the sections of the remote changelog (`CHANGELOG.md`, `CHANGES.md` or `HISTORY.md`, with one heading per version) that the local one does not have, if there are any. It only fetches: the installed files and local branches are not changed.

### Updating a Tool

To pull the latest changes for a specific tool:

```sh
git-repo --update <local_name>
```

This will `git pull` the latest changes and run the build script again if the code changed since the last recorded build. Local modifications, including new files, are stashed before pulling and restored afterward, even if the pull fails.

-   `--branch <branch>`: switch to another branch before pulling.
-   `--no-build`: do not run the build script (also accepted when installing).

The build script inherits your environment, so set any variables it needs when updating too.

### Removing a Tool

To completely remove a tool, including its cloned repository and the executable wrapper:

```sh
git-repo --remove <local_name>
```

You will be prompted for confirmation before deletion. Only the name of an installed tool is accepted, never a path.

### Reinstalling a Tool

If a tool's installation is broken, you can force a fresh install using `--reinstall`. This will first remove the existing files and then clone and set it up again.

```sh
git-repo <local_name> <github_url> --reinstall
```

## How It Works

`git-repo` manages tools in a specific directory structure. By default:

-   **Base Directory (`TOOLS_BASE_DIR`):** Repositories are cloned into `~/.local/share/tools/`.
-   **Bin Directory (`TOOLS_BIN_DIR`):** Executable wrappers are created in `~/.local/bin/`.

When you install a tool, `git-repo`:
1.  Clones the repository into `<base_dir>/<local_name>`.
2.  Looks for an optional build script (`build.sh` on Unix, `build.ps1` on Windows) and executes it.
3.  Looks for a run script (`run.sh` on Unix, `run.ps1` on Windows) and creates a wrapper script in your `<bin_dir>` that executes it.

## Configuration

You can customize the base and bin directories by setting the following environment variables:

-   `TOOLS_BASE_DIR`: The absolute path to the directory where you want to store the cloned repositories.
-   `TOOLS_BIN_DIR`: The absolute path to the directory where executable wrappers should be created. Ensure this directory is in your system's `PATH`.