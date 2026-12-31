//! Names of nodes. The server names a node in answers as `index.kind.#file.path` and reads the short form
//! `index.#file` in questions, where `file` is its number for one parsed file.

/// `index.kind.#file.path`, split into the index, the kind and the path.
pub fn parse_handle(handle: &str) -> Option<(u32, u32, &str)> {
    let (index, kind, _, path) = handle_parts(handle)?;
    Some((index, kind, path))
}

/// The most digits of the three numbers of a handle, with the marks between them.
const NUMBERS_LENGTH: usize = 44;

fn push_number(text: &mut String, number: u64) {
    let mut digits = [0; 20];
    let mut from = digits.len();
    let mut rest = number;
    while from == digits.len() || rest > 0 {
        from -= 1;
        digits[from] = b'0' + (rest % 10) as u8;
        rest /= 10;
    }
    text.extend(digits[from..].iter().map(|digit| char::from(*digit)));
}

/// `index.kind.#file.path`. Answers name a node with nearly every symbol and signature, so it is put together in one
/// allocation, without the formatter.
pub fn handle_of((index, kind): (u32, u32), file: u64, path: &str) -> String {
    let mut handle = String::with_capacity(NUMBERS_LENGTH + path.len());
    push_number(&mut handle, u64::from(index));
    handle.push('.');
    push_number(&mut handle, u64::from(kind));
    handle.push_str(".#");
    push_number(&mut handle, file);
    handle.push('.');
    handle.push_str(path);
    handle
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
    fn a_handle_is_its_numbers_and_its_path() {
        assert_eq!(handle_of((12, 265), 77, "/src/a.b.ts"), "12.265.#77./src/a.b.ts");
        let largest = format!("0.{}.#{}.", u32::MAX, u64::MAX);
        assert_eq!(handle_of((0, u32::MAX), u64::MAX, ""), largest);
    }

    #[test]
    fn handles_split_into_index_kind_file_and_path() {
        assert_eq!(parse_handle("12.265.#77./src/a.b.ts"), Some((12, 265, "/src/a.b.ts")));
        assert_eq!(request_handle("12.265.#77./src/a.b.ts").as_deref(), Some("12.#77"));
        assert_eq!(parse_handle("12.265./src/a.b.ts"), None);
        assert_eq!(parse_handle("12"), None);
    }
}
