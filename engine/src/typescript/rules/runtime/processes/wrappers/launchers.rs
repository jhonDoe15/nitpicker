//! `no-wrapper-only-timeout.mts`: which commands only start another process.
use crate::typescript::rules::runtime::processes::output::growing_commands::base_name;
use crate::typescript::strings::is_space;
use regex::Regex;
use std::sync::LazyLock;

const LAUNCHERS: [&str; 14] = [
    "sh",
    "bash",
    "zsh",
    "dash",
    "ksh",
    "cmd",
    "cmd.exe",
    "powershell",
    "powershell.exe",
    "pwsh",
    "npx",
    "npx.cmd",
    "gradlew.bat",
    "mvnw.cmd",
];
const PACKAGE_MANAGERS: [&str; 6] = ["npm", "npm.cmd", "yarn", "yarn.cmd", "pnpm", "pnpm.cmd"];
const SCRIPT_RUNS: [&str; 13] = [
    "run",
    "run-script",
    "rum",
    "urn",
    "exec",
    "x",
    "dlx",
    "test",
    "tst",
    "t",
    "start",
    "stop",
    "restart",
];
const POSIX_SHELLS: [&str; 5] = ["sh", "bash", "zsh", "dash", "ksh"];
const VALUE_FLAGS: [&str; 8] = [
    "--filter",
    "-F",
    "--dir",
    "-C",
    "--prefix",
    "--cwd",
    "-w",
    "--workspace",
];

static SCRIPT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\.(?:sh|bat|cmd|ps1)$").expect("pattern"));
static COMPOUND: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[;|&\n`]|\$\(").expect("pattern"));
static QUOTED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"'[^']*'|"[^"]*""#).expect("pattern"));
static REDIRECT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[0-9]*>&[0-9]+|&>").expect("pattern"));

/// `text.trim().split(/\s+/u)`.
pub fn words(text: &str) -> Vec<String> {
    let trimmed = text.trim_matches(is_space);
    if trimmed.is_empty() {
        return vec![String::new()];
    }
    trimmed
        .split(is_space)
        .filter(|word| !word.is_empty())
        .map(str::to_string)
        .collect()
}

fn is_launcher(command: Option<&str>) -> bool {
    let Some(command) = command else { return false };
    let name = base_name(command);
    LAUNCHERS.contains(&name.to_lowercase().as_str()) || SCRIPT.is_match(name)
}

/// `isCompound`: the text chains commands, pipes, redirects or substitutes, outside quotes.
pub fn is_compound(text: &str) -> bool {
    let unquoted = QUOTED.replace_all(text, " ");
    COMPOUND.is_match(&REDIRECT.replace_all(&unquoted, " "))
}

fn runs_script(tokens: &[String]) -> bool {
    let subcommand = tokens.iter().enumerate().find(|(index, token)| {
        let previous = index
            .checked_sub(1)
            .map(|previous| tokens[previous].as_str())
            .unwrap_or_default();
        !(token.starts_with('-') || VALUE_FLAGS.contains(&previous))
    });
    subcommand.is_some_and(|(_, token)| SCRIPT_RUNS.contains(&token.as_str()))
}

fn starts_wrapper(command: Option<&str>, tokens: &[String]) -> bool {
    if command.is_some_and(|command| PACKAGE_MANAGERS.contains(&base_name(command).to_lowercase().as_str())) {
        return runs_script(tokens);
    }
    is_launcher(command)
}

fn script_wraps(script: Option<&str>) -> bool {
    let Some(script) = script.filter(|script| !script.trim_matches(is_space).is_empty()) else {
        return false;
    };
    let words = words(script);
    is_compound(script) || starts_wrapper(words.first().map(String::as_str), &words[1..])
}

/// `/^-[a-z]+$/u`.
fn is_short_flag(token: &str) -> bool {
    token
        .strip_prefix('-')
        .is_some_and(|rest| !rest.is_empty() && rest.chars().all(|character| character.is_ascii_lowercase()))
}

/// `fileWrapper`: the command, when it only starts another process.
pub fn file_wrapper(command: Option<&str>, tokens: &[String]) -> Option<String> {
    let command = command.filter(|command| starts_wrapper(Some(command), tokens))?;
    if !POSIX_SHELLS.contains(&base_name(command)) {
        return Some(format!("`{command}`"));
    }
    let flag = tokens
        .iter()
        .position(|token| is_short_flag(token) && token.contains('c'));
    let wraps = match flag {
        None => tokens.iter().any(|token| !token.starts_with('-')),
        Some(flag) => script_wraps(tokens.get(flag + 1).map(String::as_str)),
    };
    wraps.then(|| format!("`{command}`"))
}

/// `shellWrapper`: what a command line given to a shell starts.
pub fn shell_wrapper(text: Option<&str>) -> Option<String> {
    let text = text?;
    if is_compound(text) {
        return Some("a shell".to_string());
    }
    let words = words(text);
    file_wrapper(words.first().map(String::as_str), &words[1..])
}
