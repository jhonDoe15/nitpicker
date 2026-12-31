//! Names that say that a value is a path, a host or a separator.
use crate::java::review::call_texts::calls::last_name;
use crate::java::review::call_texts::words::words;
use crate::java::review::source::{Source, Span};
use rustc_hash::FxHashSet;

fn is_directory_word(word: &str) -> bool {
    matches!(
        word,
        "path"
            | "pathname"
            | "dir"
            | "dirname"
            | "directory"
            | "folder"
            | "root"
            | "base"
            | "route"
            | "pkg"
            | "home"
            | "homedir"
    )
}

fn is_host_word(word: &str) -> bool {
    matches!(word, "domain" | "host" | "hostname" | "origin")
}

fn has_last_word(name: Option<&str>, wanted: impl Fn(&str) -> bool) -> bool {
    match &name.map(words).unwrap_or_default()[..] {
        [.., before, last] => wanted(last) || (last == "name" && before == "package"),
        [last] => wanted(last),
        [] => false,
    }
}

pub fn is_directory(name: Option<&str>) -> bool {
    has_last_word(name, is_directory_word)
}

pub fn is_host(name: Option<&str>) -> bool {
    has_last_word(name, is_host_word)
}

pub fn is_location(name: Option<&str>) -> bool {
    has_last_word(name, |word| {
        is_directory_word(word) || is_host_word(word) || matches!(word, "url" | "uri" | "filename")
    })
}

pub fn is_separator(name: &str) -> bool {
    words(name)
        .iter()
        .any(|word| matches!(word.as_str(), "sep" | "separator" | "slash" | "delimiter"))
}

fn is_string_call(name: &str) -> bool {
    matches!(
        name,
        "toString"
            | "getPath"
            | "getRequestURI"
            | "getServletPath"
            | "getPathInfo"
            | "getContextPath"
            | "getHost"
            | "getCanonicalPath"
            | "getAbsolutePath"
            | "getPackageName"
            | "getRequestURL"
    )
}

/// Whether a receiver is a `String`; `plain` when it is a variable.
pub fn is_string(source: &Source, receiver: Span, strings: &FxHashSet<&str>, plain: bool) -> bool {
    let last = source.text(receiver.to - 1);
    if plain {
        return strings.contains(last);
    }
    last == ")" && last_name(source, receiver).is_some_and(is_string_call)
}
