//! The statics of `lazy_static!` and `thread_local!`, which the file's tree holds as tokens.
use crate::engine::source::SourceFile;
use crate::rust::rules::support::View;

const LAZY: &[&str] = &["lazy_static", "thread_local"];

/// The file with the statics of `lazy_static!` and `thread_local!` as plain items at their places, if it has any.
pub fn opened(file: &SourceFile) -> Option<SourceFile> {
    if !LAZY.iter().any(|name| file.text.contains(name)) {
        return None;
    }
    let view = View::of(file);
    let mut text = file.text.clone().into_bytes();
    let named = |node: &u32| {
        let name = view
            .field(*node, "macro")
            .map(|name| view.text(name))
            .unwrap_or_default();
        LAZY.contains(&name.rsplit("::").next().unwrap_or_default())
    };
    let mut found = false;
    for call in view
        .all()
        .filter(|node| view.kind(*node) == "macro_invocation")
        .filter(named)
    {
        let (start, end) = (view.nodes[call as usize].start, view.nodes[call as usize].end);
        let whole = &file.text[start..end];
        let (Some(open), Some(close)) = (whole.find('{'), whole.rfind('}')) else {
            continue;
        };
        let refs = whole.match_indices("static ref ").map(|(at, _)| at + "static ".len());
        let blanks = (0..=open)
            .chain(refs.flat_map(|at| at..at + "ref".len()))
            .chain(close..whole.len());
        for at in blanks
            .map(|at| start + at)
            .filter(|at| file.text.as_bytes()[*at] != b'\n')
        {
            text[at] = b' ';
        }
        found = true;
    }
    let text = String::from_utf8(text).ok().filter(|_| found)?;
    let tree = crate::engine::runner::parse_text(&text, &crate::rust::Rust)?;
    Some(SourceFile {
        path: file.path.clone(),
        text,
        tree,
        names: Default::default(),
        lone_returns: Vec::new(),
        above: Default::default(),
        patterns: Default::default(),
    })
}
