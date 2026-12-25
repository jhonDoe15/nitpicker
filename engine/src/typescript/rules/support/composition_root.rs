//! Whether the file is a composition root: the preset's facts say so (its `compositionRootPattern` option is
//! applied there), and without them the default root names decide.
use crate::typescript::rules::Context;
use regex::Regex;
use std::sync::LazyLock;

static COMPOSITION_ROOT: LazyLock<Regex> = LazyLock::new(|| {
    let file = r"(?:main|server|composition-root)\.[cm]?[jt]sx?";
    Regex::new(&format!("(?:^|/)(?:main/(?:{file}|composition-root/.+)|src/{file})$")).expect("pattern")
});

/// The file's `{rule}.composition-root` setting, or the default root names when the run gives none.
pub fn is_composition_root(context: &Context, rule: &str) -> bool {
    match context.setting(&format!("{rule}.composition-root")) {
        Some(answer) => answer == "true",
        None => is_composition_root_path(&context.file.path),
    }
}

/// Whether the path is one of the default root names.
pub fn is_composition_root_path(path: &str) -> bool {
    COMPOSITION_ROOT.is_match(&path.replace('\\', "/"))
}
