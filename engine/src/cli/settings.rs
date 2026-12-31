//! The part of `--help` about what every command takes.
use std::fmt::Write as _;

/// The run settings and debug switches every command takes.
pub fn settings() -> String {
    use crate::engine::settings::{DEBUG, SETTINGS};
    let flags: Vec<(String, &str)> = SETTINGS
        .iter()
        .map(|setting| {
            (
                format!("{} {}", setting.flag, setting.value.unwrap_or(""))
                    .trim_end()
                    .to_string(),
                setting.help,
            )
        })
        .collect();
    let width = flags.iter().map(|(flag, _)| flag.len()).max().unwrap_or(0);
    let mut text = String::from(
        "Run settings (any command; also keys of a --run file):\n  --run <file.json>  flags as a JSON object: {\"rules\": \"A,B\", \"lombok\": true, \"custom-rules\": [\"x\", \"y\"]}\n",
    );
    for (flag, help) in &flags {
        let _ = writeln!(text, "  {flag:width$}  {help}");
    }
    text.push_str("\nDebug switches: --debug <name>[=<value>],...\n");
    for switch in DEBUG {
        let _ = writeln!(text, "  {}{}", switch.name, switch.help);
    }
    text
}
