pub mod blocking;
mod cancel;
pub mod select;
#[cfg(test)]
mod tests;
pub mod unflushed;

use crate::engine::source::SourceFile;
use crate::rust::rules::crates::model_of;

pub fn in_tokio(path: &str) -> Option<&str> {
    let inner = path.find("::tokio::").map(|at| at + "::".len());
    path.starts_with("tokio::")
        .then_some(path)
        .or_else(|| inner.map(|at| &path[at..]))
}

pub fn uses_tokio(file: &SourceFile) -> bool {
    file.text.contains("tokio") || model_of(file).dependency("tokio").is_some()
}
