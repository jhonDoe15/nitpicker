//! Rules about the names of files, folders and types.
pub mod file_name_casing;
pub mod forms;
mod generic_words;
pub mod no_generic_name;

/// The file's path from the project root split into its parts, or only its name when it lies outside the project.
pub fn project_parts(display: &str) -> Vec<String> {
    let inside = !display.is_empty() && !display.starts_with("..") && !display.starts_with('/');
    if inside {
        display.split('/').map(str::to_string).collect()
    } else {
        vec![display.rsplit('/').next().unwrap_or("").to_string()]
    }
}
