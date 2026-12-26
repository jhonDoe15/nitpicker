//! `shell-command-fix.mts`: the program with its arguments as an array, without a shell.
mod drop_shell;
mod exec_file;

pub use drop_shell::drop_shell_fix;
pub use exec_file::exec_file_fix;

use regex::Regex;
use std::sync::LazyLock;

static SHELL_SYNTAX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r##"[|&;<>()$`\\"'*?\[\]{}~#!\n\r]"##).expect("pattern"));

fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\\', "\\\\").replace('\'', "\\'"))
}
