//! The class files next to a file's classes that none of them accounts for.
use super::super::processor_audit::class_file;
use super::access::ACC_SYNTHETIC;
use std::path::PathBuf;

/// The class files beside the top-level class `top` whose names start with its own and that no class of the file
/// accounts for. javac's own helper classes (switch maps, access tags) are synthetic and do not count.
pub fn unaccounted(top: &str, binaries: &[String], directories: &[PathBuf]) -> Vec<String> {
    let relative = top.replace('.', "/");
    let Some(directory) = directories
        .iter()
        .map(|root| root.join(format!("{relative}.class")))
        .find(|path| path.is_file())
        .and_then(|path| path.parent().map(PathBuf::from))
    else {
        return Vec::new();
    };
    let simple = top.rsplit('.').next().unwrap_or(top);
    let package = top.strip_suffix(simple).unwrap_or_default();
    let Ok(entries) = std::fs::read_dir(&directory) else {
        return Vec::new();
    };
    let mut found: Vec<String> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            entry
                .file_name()
                .to_str()
                .and_then(|name| name.strip_suffix(".class"))
                .map(String::from)
        })
        .filter(|stem| stem.strip_prefix(simple).is_some_and(|rest| rest.starts_with('$')))
        .map(|stem| format!("{package}{stem}"))
        .filter(|binary| !binaries.contains(binary))
        .filter(|binary| {
            class_file(binary, directories)
                .is_some_and(|class| class.access & ACC_SYNTHETIC == 0 && class.nested.is_some() && !class.generated)
        })
        .collect();
    found.sort();
    found
}
