use clap::Parser;
use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, exit};

// Only import Unix permissions on Unix systems
#[cfg(target_family = "unix")]
use std::os::unix::fs::PermissionsExt;

#[derive(Parser, Debug)]
#[command(author, version = "1.18.0", about = "Automates setup, update, and removal of Git projects")]
struct Cli {
    #[arg(short, long)]
    remove: Option<String>,

    #[arg(short, long)]
    update: Option<String>,

    #[arg(long)]
    reinstall: bool,

    #[arg(short, long)]
    list: bool,

    #[arg(short, long)]
    branch: Option<String>,

    repo_name: Option<String>,
    github_url: Option<String>,
}

fn log_info(msg: &str) { println!("[INFO] {}", msg); }
fn log_warn(msg: &str) { eprintln!("[WARN] {}", msg); }
fn log_error(msg: &str) -> ! { eprintln!("[ERROR] {}", msg); exit(1); }

// Cross-Platform Paths
fn get_paths() -> (PathBuf, PathBuf) {
    let home = env::var("HOME")
        .or_else(|_| env::var("USERPROFILE"))
        .unwrap_or_else(|_| String::from("."));
    
    let home_path = PathBuf::from(home);
    
    let base_dir = env::var("TOOLS_BASE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| home_path.join(".local").join("share").join("tools"));
        
    let bin_dir = env::var("TOOLS_BIN_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| home_path.join(".local").join("bin"));

    (base_dir, bin_dir)
}

fn run_command(cmd: &str, args: &[&str], current_dir: Option<&Path>) -> bool {
    let mut command = Command::new(cmd);
    command.args(args);
    if let Some(dir) = current_dir { command.current_dir(dir); }
    
    match command.status() {
        Ok(status) => status.success(),
        Err(_) => false,
    }
}

fn ask_confirmation(prompt: &str) -> bool {
    print!("{}", prompt);
    io::stdout().flush().unwrap();
    let mut input = String::new();
    io::stdin().read_line(&mut input).unwrap();
    input.trim().to_lowercase() == "yes"
}

// ==========================================
// OS-Specific Build and Run Logic
// ==========================================

#[cfg(target_family = "unix")]
fn handle_build_script(project_dir: &Path) {
    let build_script = project_dir.join("build.sh");
    if build_script.exists() {
        log_info("Found build.sh. Executing...");
        let mut perms = fs::metadata(&build_script).unwrap().permissions();
        perms.set_mode(0o755); // Make it executable
        fs::set_permissions(&build_script, perms).unwrap();
        
        if !run_command("./build.sh", &[], Some(project_dir)) {
            log_error("Build script failed.");
        }
    }
}

#[cfg(target_family = "unix")]
fn create_wrapper(target_bin: &Path, project_dir: &Path) {
    let run_script = project_dir.join("run.sh");
    if run_script.exists() {
        log_info("Found run.sh. Linking to binary folder...");
        let mut perms = fs::metadata(&run_script).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&run_script, perms).unwrap();
        
        // Creates a bash wrapper that points to the run.sh script
        let content = format!("#!/bin/bash\n\"{}\" \"$@\"\n", run_script.display());
        fs::write(target_bin, content).unwrap();
        
        let mut target_perms = fs::metadata(target_bin).unwrap().permissions();
        target_perms.set_mode(0o755);
        fs::set_permissions(target_bin, target_perms).unwrap();
    } else {
        log_warn("No run.sh found. Skipping executable creation.");
    }
}

#[cfg(target_family = "windows")]
fn handle_build_script(project_dir: &Path) {
    let build_script = project_dir.join("build.ps1");
    if build_script.exists() {
        log_info("Found build.ps1. Executing via PowerShell...");
        let script_str = build_script.to_str().unwrap();
        if !run_command("powershell", &["-ExecutionPolicy", "Bypass", "-File", script_str], Some(project_dir)) {
            log_error("Build script failed.");
        }
    }
}

#[cfg(target_family = "windows")]
fn create_wrapper(target_bin: &Path, project_dir: &Path) {
    let run_script = project_dir.join("run.ps1");
    if run_script.exists() {
        log_info("Found run.ps1. Linking to binary folder...");
        // On Windows, the binary must be a .bat file
        let target_bat = target_bin.with_extension("bat");
        
        // Creates a batch file that triggers the PowerShell run script
        let content = format!("@echo off\npowershell -ExecutionPolicy Bypass -File \"{}\" %*\n", run_script.display());
        fs::write(target_bat, content).unwrap();
    } else {
        log_warn("No run.ps1 found. Skipping executable creation.");
    }
}

// ==========================================
// Core Operations
// ==========================================

fn cleanup_project(repo_name: &str) {
    let (base_dir, bin_dir) = get_paths();
    let project_dir = base_dir.join(repo_name);
    
    let mut symlink_dest = bin_dir.join(repo_name);
    if cfg!(target_family = "windows") {
        symlink_dest.set_extension("bat");
    }

    log_info(&format!("Cleaning up files for '{}'...", repo_name));

    if symlink_dest.exists() {
        let _ = fs::remove_file(&symlink_dest);
    }
    if project_dir.exists() {
        if fs::remove_dir_all(&project_dir).is_ok() {
            log_info("Project directory removed.");
        } else {
            log_warn("Failed to remove project directory. Check permissions.");
        }
    }
}

fn remove_project(repo_name: &str) {
    log_info(&format!("Initiating removal for '{}'...", repo_name));
    println!("WARNING: This will permanently delete the project files and executable link.");
    
    if !ask_confirmation("Are you sure? (type 'yes' to confirm): ") {
        log_info("Removal cancelled.");
        return;
    }
    cleanup_project(repo_name);
    log_info("Removal completed.");
}

fn update_project(repo_name: &str) {
    let (base_dir, _) = get_paths();
    let project_dir = base_dir.join(repo_name);

    if !project_dir.exists() { log_error("Project directory does not exist."); }
    if !project_dir.join(".git").exists() { log_error("Not a Git repository."); }

    log_info("Checking for local changes...");
    let diff_status = Command::new("git").arg("diff").arg("--quiet").current_dir(&project_dir).status().unwrap();
    let stashed = if !diff_status.success() {
        log_info("Stashing local changes...");
        run_command("git", &["stash", "push", "-m", "Auto update stash"], Some(&project_dir))
    } else { false };

    log_info("Pulling latest changes...");
    if !run_command("git", &["pull"], Some(&project_dir)) { log_error("Git pull failed."); }

    if stashed {
        log_info("Popping stashed changes...");
        run_command("git", &["stash", "pop"], Some(&project_dir));
    }
    log_info("Update completed.");
}

fn setup_project(repo_name: &str, github_url: &str, branch: Option<String>) {
    let (base_dir, bin_dir) = get_paths();
    let project_dir = base_dir.join(repo_name);
    let target_bin = bin_dir.join(repo_name);
   
    fs::create_dir_all(&base_dir).unwrap_or_else(|_| log_error("Failed to create base directory."));
    fs::create_dir_all(&bin_dir).unwrap_or_else(|_| log_error("Failed to create bin directory."));

    if project_dir.exists() {
        log_warn("Repository already exists. Skipping clone.");
    } else {
        log_info(&format!("Cloning '{}'...", github_url));
        let mut git_args = vec!["clone"];
        if let Some(ref b) = branch { git_args.push("--branch"); git_args.push(b); }
        git_args.push(github_url);
        git_args.push(project_dir.to_str().unwrap());
        if !run_command("git", &git_args, None) { log_error("Failed to clone repository."); }
    }

    // Call the OS-specific functions
    handle_build_script(&project_dir);
    create_wrapper(&target_bin, &project_dir);
    
    log_info("Project setup completed successfully!");
}

fn list_projects() {
    let (base_dir, _) = get_paths();
    if !base_dir.exists() { return; }

    println!("-----------------------------------------");
    println!("Managed Projects:");
    println!("-----------------------------------------");

    let mut count = 0;
    if let Ok(entries) = fs::read_dir(base_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() && path.join(".git").exists() {
                let repo_name = path.file_name().unwrap().to_string_lossy();
                println!(" - {}", repo_name);
                count += 1;
            }
        }
    }
    
    if count == 0 {
        println!("No projects found.");
    } else {
        println!("-----------------------------------------");
        println!("Total projects found: {}", count);
    }
}

fn main() {
    let cli = Cli::parse();

    if let Some(repo) = cli.remove {
        remove_project(&repo);
    } else if let Some(repo) = cli.update {
        update_project(&repo);
    } else if cli.list {
        list_projects();
    } else if let (Some(repo), Some(url)) = (&cli.repo_name, &cli.github_url) {
        if cli.reinstall {
            log_info(&format!("Reinstalling '{}'...", repo));
            if ask_confirmation("This will delete local changes. Proceed? (yes): ") {
                cleanup_project(repo);
                setup_project(repo, url, cli.branch);
            }
        } else {
            setup_project(repo, url, cli.branch);
        }
    } else {
        log_error("Invalid arguments. Use --help to see usage.");
    }
}