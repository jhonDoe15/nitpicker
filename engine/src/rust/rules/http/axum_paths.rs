use crate::engine::FileRule;
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::bindings::{Bindings, Hint, base};
use crate::rust::rules::crates::{dependency, major_minor, model_of, resolved};
use crate::rust::rules::support::{View, arguments, callee, receiver, report};

const ID: &str = "no-axum-path-syntax-mismatch";

const ROUTES: &[&str] = &["route", "route_service", "nest", "nest_service"];

const ROUTERS: &[&str] = &["axum::Router", "axum::routing::Router"];

const BRACES_SINCE: (u64, u64) = (0, 8);

const STEPS: usize = 8;

pub struct AxumPathSyntax;

impl FileRule for AxumPathSyntax {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        if !file.text.contains("outer") || file.text.contains("without_v07_checks") {
            return;
        }
        if model_of(file).depends_on_many("axum") {
            return;
        }
        let view = View::of(file);
        let Some(version) = dependency(&view, "axum") else {
            return;
        };
        let Some(minor) = major_minor(&version) else { return };
        let bindings = view.bindings();
        for call in view.all().filter(|node| view.kind(*node) == "call_expression") {
            let Some(name) = callee(&view, call).filter(|name| ROUTES.contains(name)) else {
                continue;
            };
            let Some(path) = arguments(&view, call).first().copied() else {
                continue;
            };
            let Some(wrong) = literal(&view, path).and_then(|text| mismatch(text, minor >= BRACES_SINCE)) else {
                continue;
            };
            if name.starts_with("nest") && wrong.right.contains('*') {
                continue;
            }
            if receiver(&view, call).is_some_and(|router| routes(&view, &bindings, router, STEPS)) {
                report(&view, path, ID, message(&wrong, minor), out);
            }
        }
    }
}

struct Wrong<'t> {
    segment: &'t str,
    right: String,
}

fn literal<'f>(view: &View<'f>, node: u32) -> Option<&'f str> {
    if !matches!(view.kind(node), "string_literal" | "raw_string_literal") {
        return None;
    }
    let text = view.text(node).trim_start_matches('r').trim_matches('#');
    text.strip_prefix('"')?.strip_suffix('"')
}

fn named(name: &str) -> bool {
    !name.is_empty() && !name.contains(['{', '}', ':', '*'])
}

fn mismatch(path: &str, braces: bool) -> Option<Wrong<'_>> {
    path.split('/').skip(1).find_map(|segment| {
        let right = if braces {
            match segment.strip_prefix(':') {
                Some(name) => named(name).then(|| format!("{{{name}}}")),
                None => segment
                    .strip_prefix('*')
                    .filter(|name| named(name))
                    .map(|name| format!("{{*{name}}}")),
            }
        } else {
            let inner = segment.strip_prefix('{')?.strip_suffix('}')?;
            match inner.strip_prefix('*') {
                Some(name) => named(name).then(|| format!("*{name}")),
                None => named(inner).then(|| format!(":{inner}")),
            }
        };
        right.map(|right| Wrong { segment, right })
    })
}

fn routes(view: &View, bindings: &Bindings, node: u32, steps: usize) -> bool {
    let mut root = node;
    while view.kind(root) == "call_expression" {
        match receiver(view, root) {
            Some(inner) => root = inner,
            None => break,
        }
    }
    if view.kind(root) == "call_expression" {
        let made = resolved(view, root);
        return made.is_some_and(|path| {
            path.rsplit_once("::")
                .is_some_and(|(ty, name)| ROUTERS.contains(&ty) && matches!(name, "new" | "default"))
        });
    }
    let Some(binding) = bindings.resolve(root) else {
        return false;
    };
    if let Hint::Written(ty) = &binding.hint {
        return ROUTERS.iter().any(|router| {
            ty.trim_start_matches(['&', ' '])
                .trim_start_matches("mut ")
                .starts_with(router)
        }) && base(ty) == "Router";
    }
    let value = (view.kind(binding.holder) == "let_declaration")
        .then(|| view.field(binding.holder, "value"))
        .flatten();
    steps > 0 && value.is_some_and(|value| routes(view, bindings, value, steps - 1))
}

fn message(wrong: &Wrong, (major, minor): (u64, u64)) -> String {
    let Wrong { segment, right } = wrong;
    let effect = if (major, minor) >= BRACES_SINCE || right.starts_with('*') {
        "panics on this form when the router is built"
    } else {
        "reads this as plain text, so the route never matches a real value"
    };
    format!("`{segment}` is the path syntax of another axum version: axum {major}.{minor} {effect}. Write `{right}`.")
}
