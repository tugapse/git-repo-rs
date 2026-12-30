//! Messages to the terminal and questions to the user.

use std::io::{self, Write};

pub fn info(msg: &str) {
    println!("[INFO] {}", msg);
}

pub fn warn(msg: &str) {
    eprintln!("[WARN] {}", msg);
}

pub fn error(msg: &str) {
    eprintln!("[ERROR] {}", msg);
}

/// True only when the user types "yes".
pub fn confirm(question: &str) -> bool {
    print!("{} ", question);
    let _ = io::stdout().flush();
    let mut input = String::new();
    io::stdin().read_line(&mut input).is_ok() && input.trim().eq_ignore_ascii_case("yes")
}
