use std::sync::LazyLock;

use rayon::prelude::*;
use regex::Regex;
use serde_json::{Map, Value};

static LITERALS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r#""""(?s:.)*?""""#,
        r"|//[^\n]*",
        r"|/\*(?s:.)*?\*/",
        r#"|"(?:\\[^\n\r\x{2028}\x{2029}]|[^"\\\n])*""#,
        r"|'(?:\\[^\n\r\x{2028}\x{2029}]|[^'\\\n])*'",
    ))
    .expect("a valid pattern")
});

/// JavaScript counts U+FEFF as white space and U+0085 not, the other way round from Rust. Each is replaced by a
/// character of the same length that Rust classes the right way.
pub fn spaced_as_javascript(text: &str) -> String {
    text.replace('\u{feff}', "\u{3000}").replace('\u{85}', "\u{a4}")
}

/// Blanks byte for byte, keeping line breaks. The range must cover whole characters.
pub fn blank(bytes: &mut [u8]) {
    for byte in bytes {
        if *byte != b'\n' {
            *byte = b' ';
        }
    }
}

/// The text with its literals and comments blanked, or only its comments. Offsets agree with the text.
pub fn blanked(text: &str, only_comments: bool) -> String {
    let mut bytes = text.as_bytes().to_vec();
    for found in LITERALS.find_iter(text) {
        if only_comments && !found.as_str().starts_with('/') {
            continue;
        }
        blank(&mut bytes[found.range()]);
    }
    String::from_utf8(bytes).expect("whole characters are blanked")
}

/// Runs a `--files <list> --out <json>` command: each file that can be read is answered under its own name.
pub fn answer_per_file(command: &'static str, args: &[String], answer: fn(&str) -> Vec<Value>) {
    let mut arguments = crate::cli::Args::new(command, args);
    let (mut files, mut out) = (None, None);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--files" => files = Some(arguments.value("--files")),
            "--out" => out = Some(arguments.value("--out")),
            _ => arguments.unknown(&argument),
        }
    }
    let files = crate::cli::args::lines(&arguments.required(files, "--files"));
    let out = arguments.required(out, "--out");
    let read = |file: &String| {
        let bytes = std::fs::read(file).ok()?;
        Some((file.clone(), Value::Array(answer(&String::from_utf8_lossy(&bytes)))))
    };
    let answers: Map<String, Value> = files
        .par_iter()
        .filter_map(read)
        .collect::<Vec<_>>()
        .into_iter()
        .collect();
    crate::cli::args::write(&out, &Value::Object(answers).to_string());
}
