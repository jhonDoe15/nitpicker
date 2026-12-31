//! Documentation comments whose parse errors Checkstyle words in ways this parser does not follow.
use regex::Regex;
use std::sync::LazyLock;

/// `<!` that opens no comment, and a character outside ASCII in the name of a tag, element, type, member or parameter.
static UNREAD: LazyLock<Option<Regex>> = LazyLock::new(|| {
    let name = r"[0-9A-Za-z_.#]*(?:\([0-9A-Za-z_.,\s\[\]]*)?";
    let named = r"(?:@(?:see|serialField|param)|\{@(?:link|linkplain|value))\s+";
    Regex::new(&format!(
        r"<!(?:[^-]|-[^-]|-?$)|(?:<[0-9A-Za-z]*|@|{named}{name})[^\x00-\x7F]"
    ))
    .ok()
});

/// An inline tag whose text Checkstyle takes as it is.
static VERBATIM: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"\{@(?:code|literal)\s[^{}]*\}").ok());

pub fn holds(body: &str) -> bool {
    if body.is_ascii() && !body.contains("<!") {
        return false;
    }
    let (Some(unread), Some(verbatim)) = (UNREAD.as_ref(), VERBATIM.as_ref()) else {
        return true;
    };
    unread.is_match(&verbatim.replace_all(body, ""))
}
