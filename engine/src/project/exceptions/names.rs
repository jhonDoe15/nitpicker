//! The names in findings and exception entries, as `shared/exceptions` compares them.
use crate::project::js_trim;
use std::borrow::Cow;

/// A function's name without its parameters, its parts joined by dots. An opening parenthesis inside backquotes
/// belongs to the name.
pub fn normalize_function_name(name: &str) -> String {
    let mut quoted = false;
    let opened = name.chars().position(|character| {
        quoted ^= character == '`';
        character == '(' && !quoted
    });
    let units: Vec<u16> = name.encode_utf16().collect();
    let kept = String::from_utf16_lossy(&units[..opened.unwrap_or(units.len())]);
    let bare = js_trim(&kept).replace("::", ".");
    if bare.is_empty() { name.to_string() } else { bare }
}

fn lambda_method(method: &str) -> Option<&str> {
    let (method, number) = method.strip_prefix("lambda$")?.rsplit_once('$')?;
    let is_numbered = !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit());
    let is_one_line = !method.contains(['\n', '\r', '\u{2028}', '\u{2029}']);
    (is_numbered && is_one_line && !method.is_empty()).then_some(method)
}

/// `Outer.Inner.method` for the `package.Outer$Inner#method(descriptor)` that pit writes.
fn pit_function_name(symbol: &str) -> Option<String> {
    let (class, method) = symbol.split_once('#')?;
    let class = class.rsplit_once('.').map_or(class, |(_, class)| class);
    let own = class.rsplit_once('$').map_or(class, |(_, own)| own);
    let method = method.split_once('(').map_or(method, |(method, _)| method);
    let name = match (method, lambda_method(method).unwrap_or(method)) {
        ("<init>", _) | (_, "new") => own,
        (_, name) => name,
    };
    Some(format!("{}.{name}", class.replace('$', ".")))
}

/// The function a finding is about, as an entry names it.
pub fn function_name_of<'f>(tool: &str, symbol: Option<&'f str>) -> Option<Cow<'f, str>> {
    let symbol = symbol.filter(|symbol| !symbol.is_empty())?;
    let named = (tool == "pit").then(|| pit_function_name(symbol)).flatten();
    Some(named.map_or(Cow::Borrowed(symbol), Cow::Owned))
}

/// The second file of a clone, which its identity names.
pub fn clone_partner<'f>(rule: &str, path: &str, identity: &'f str) -> Option<&'f str> {
    if !["duplicate-clone", "duplicate-clone-size"].contains(&rule) {
        return None;
    }
    let pair = ["renamed:", "cpd:"]
        .iter()
        .find_map(|kind| identity.strip_prefix(kind))
        .unwrap_or(identity);
    let partner = pair.strip_prefix("pair:")?.strip_prefix(path)?.strip_prefix('|')?;
    let end = [":fragment:", ":occurrence:"]
        .iter()
        .filter_map(|end| partner.find(end))
        .min()?;
    Some(&partner[..end])
}
