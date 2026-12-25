//! `projectHookLacksFailureHandler`: whether a hook imported from a project file wraps `useMutation` without a failure handler.
use crate::typescript::resolve::Modules;
use regex::Regex;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};

/// The text of each project file read so far (`None` when unreadable), so a hook module is read once per run.
static SOURCES: LazyLock<Mutex<HashMap<PathBuf, Option<Arc<String>>>>> = LazyLock::new(Default::default);
static NEXT_HOOK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\n(?:export\s+)?(?:default\s+)?(?:async\s+)?(?:function|const)\s+use[A-Z]").expect("pattern")
});
static FAILURE_HANDLER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?-u:\b)(?:onError|onSettled)(?-u:\b)").expect("pattern"));
static MUTATION_CALL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?-u:\b)useMutation(?-u:\b)").expect("pattern"));

fn source_of(file: &Path) -> Option<Arc<String>> {
    if let Some(known) = SOURCES.lock().expect("lock").get(file) {
        return known.clone();
    }
    let read = crate::engine::encoding::read_typescript(file).ok().map(Arc::new);
    SOURCES.lock().expect("lock").insert(file.to_path_buf(), read.clone());
    read
}

/// The text from just inside the hook's definition to the next hook definition, as the TypeScript rule slices it
/// (from the name's length after the match start, not from its end).
fn definition_of<'t>(text: &'t str, name: &str) -> Option<&'t str> {
    let start = Regex::new(&format!(r"(?:function|const)\s+{}(?-u:\b)", regex::escape(name)))
        .ok()?
        .find(text)?
        .start();
    let mut from = (start + name.len()).min(text.len());
    while !text.is_char_boundary(from) {
        from += 1;
    }
    let rest = &text[from..];
    let end = NEXT_HOOK.find(rest).map_or(rest.len(), |next| next.start());
    Some(&rest[..end])
}

pub fn project_hook_lacks_failure_handler(specifier: &str, filename: &str, name: &str) -> bool {
    let Some(file) = Modules::shared().project_file(specifier, Path::new(filename)) else {
        return false;
    };
    let Some(text) = source_of(&file) else { return false };
    definition_of(&text, name)
        .is_some_and(|definition| MUTATION_CALL.is_match(definition) && !FAILURE_HANDLER.is_match(definition))
}
