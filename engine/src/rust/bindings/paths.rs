use crate::rust::crates::Model;
use crate::rust::rules::crates::resolved_type;
use crate::rust::rules::support::View;

const TYPE_PATHS: &[&str] = &["type_identifier", "scoped_type_identifier"];

/// The text of a path or type with every path in it resolved.
pub fn written_path<'f>(view: &View<'f>, model: &Model<'f>, node: u32) -> String {
    if let Some(path) = resolved_type(view, model, node) {
        return path;
    }
    let mut text = String::new();
    let mut copied = view.nodes[node as usize].start;
    for inner in view.below(node).filter(|inner| TYPE_PATHS.contains(&view.kind(*inner))) {
        let at = &view.nodes[inner as usize];
        if at.start < copied {
            continue;
        }
        let Some(between) = view.file.text.get(copied..at.start) else {
            continue;
        };
        text.push_str(between);
        text.push_str(&resolved_type(view, model, inner).unwrap_or_else(|| view.text(inner).to_string()));
        copied = at.end;
    }
    text.push_str(
        view.file
            .text
            .get(copied..view.nodes[node as usize].end)
            .unwrap_or_default(),
    );
    text.trim().to_string()
}

/// Types that deref to the type they wrap, so a lock inside one is still locked through it.
const WRAPPERS: &[&str] = &["Arc", "Rc", "Box", "LazyLock"];

/// The path a type's text names, references, lifetimes and `Arc`/`Rc`/`Box` taken off:
/// `std::sync::Mutex` for `&'a Arc<std::sync::Mutex<Vec<u8>>>`.
pub fn head(text: &str) -> &str {
    let mut at = text.trim();
    loop {
        at = at.trim_start_matches('&').trim_start();
        if at.starts_with('\'') {
            at = at.split_once(' ').map_or("", |(_, rest)| rest);
        }
        at = at.strip_prefix("mut ").unwrap_or(at).trim_start();
        let (path, rest) = at.split_once('<').unwrap_or((at, ""));
        let path = path.trim().trim_end_matches("::");
        if rest.is_empty() || !WRAPPERS.contains(&last(path)) {
            return path;
        }
        at = rest.strip_suffix('>').unwrap_or(rest);
    }
}

fn last(path: &str) -> &str {
    path.rsplit("::").next().unwrap_or(path)
}

/// The name a type's text ends in: `Mutex` for `&'a Arc<std::sync::Mutex<Vec<u8>>>`.
pub fn base(text: &str) -> &str {
    last(head(text))
}
