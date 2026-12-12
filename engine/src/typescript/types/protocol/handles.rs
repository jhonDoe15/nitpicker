//! Names of nodes. The server names a node in answers as `index.kind.#file.path` and reads the short form
//! `index.#file` in questions, where `file` is its number for one parsed file.

/// `index.kind.#file.path`, split into the index, the kind and the path.
pub fn parse_handle(handle: &str) -> Option<(u32, u32, &str)> {
    let (index, kind, _, path) = handle_parts(handle)?;
    Some((index, kind, path))
}

fn handle_parts(handle: &str) -> Option<(u32, u32, &str, &str)> {
    let (index, rest) = handle.split_once('.')?;
    let (kind, rest) = rest.split_once('.')?;
    let (file, path) = rest.strip_prefix('#')?.split_once('.')?;
    file.bytes().all(|byte| byte.is_ascii_digit()).then_some(())?;
    Some((index.parse().ok()?, kind.parse().ok()?, file, path))
}

/// The short form a question names a node by, `index.#file`, for a handle in the long form.
pub fn request_handle(handle: &str) -> Option<String> {
    let (index, _, file, _) = handle_parts(handle)?;
    Some(format!("{index}.#{file}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handles_split_into_index_kind_file_and_path() {
        assert_eq!(parse_handle("12.265.#77./src/a.b.ts"), Some((12, 265, "/src/a.b.ts")));
        assert_eq!(request_handle("12.265.#77./src/a.b.ts").as_deref(), Some("12.#77"));
        assert_eq!(parse_handle("12.265./src/a.b.ts"), None);
        assert_eq!(parse_handle("12"), None);
    }
}
