use crate::typescript::resolve::Modules;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

static HANDLERS: OnceLock<HashSet<PathBuf>> = OnceLock::new();

fn option<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter().position(|argument| argument == name).and_then(|at| args.get(at + 1)).map(String::as_str)
}

fn imported(line: &str) -> Option<&str> {
    let from = line.split_once("require(").or_else(|| line.split_once(" from "))?.1;
    let quoted = from.trim_start_matches(' ');
    let quote = quoted.chars().next().filter(|quote| matches!(quote, '\'' | '"'))?;
    quoted[1..].split(quote).next().filter(|source| source.starts_with('.'))
}

fn found(project: &Path, list: &str) -> HashSet<PathBuf> {
    let mut handlers = HashSet::new();
    for relative in list.lines() {
        let file = project.join(relative);
        let Ok(text) = std::fs::read_to_string(&file) else { continue };
        if !text.contains("multer") {
            continue;
        }
        let sources = text.lines().filter_map(imported);
        handlers.extend(sources.filter_map(|source| Modules::shared().followed(source, &file)));
    }
    handlers
}

pub fn scan(args: &[String]) {
    let (Some(project), Some(files)) = (option(args, "--project"), option(args, "--files")) else { return };
    let Ok(list) = std::fs::read_to_string(files) else { return };
    let _ = HANDLERS.set(found(Path::new(project), &list));
}

pub fn handles(file: &str) -> bool {
    HANDLERS.get().is_some_and(|handlers| handlers.contains(Path::new(file)))
}
