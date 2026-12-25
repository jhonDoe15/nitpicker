//! `no-pattern-compiled-in-loop` and `glob-calls.mts`: the calls that compile a glob, and where their pattern is.
pub mod compiled;
pub mod guards;

use crate::typescript::rules::repeated_work::{plain, text_of};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::time_zones::bindings::library_binding;

const MINIMATCH: &str = "minimatch";
const PICOMATCH: &str = "picomatch";
const MICROMATCH: &str = "micromatch";
const LIBRARIES: &[(&str, &[&str])] = &[
    ("path", &["path", "node:path"]),
    (MINIMATCH, &[MINIMATCH]),
    (PICOMATCH, &[PICOMATCH]),
    (MICROMATCH, &[MICROMATCH]),
];
const PATH_FLAVOURS: &[&str] = &["posix", "win32"];
const LIST_METHODS: &[&str] = &["all", "any", "contains", "every", "isMatch", "match", "not", "some"];

pub struct PatternCall<'v> {
    pub name: String,
    pub pattern: Node<'v>,
}

struct Binding {
    library: &'static str,
    name: Option<String>,
}

fn binding_of(scopes: &Scopes, node: Node) -> Option<Binding> {
    let identifier = plain(node);
    if !identifier.is("Identifier") {
        return None;
    }
    LIBRARIES.iter().find_map(|(library, packages)| {
        library_binding(scopes, identifier, packages).map(|binding| Binding {
            library,
            name: binding.name,
        })
    })
}

fn is_bare_path(binding: Option<Binding>) -> bool {
    binding.is_some_and(|binding| binding.library == "path" && binding.name.is_none())
}

fn is_path_module(scopes: &Scopes, node: Node) -> bool {
    let object = plain(node);
    if let Some(binding) = binding_of(scopes, object).filter(|binding| binding.library == "path") {
        return binding.name.as_deref().is_none_or(|name| PATH_FLAVOURS.contains(&name));
    }
    object.is("MemberExpression")
        && !object.flag("computed")
        && object.node("property").is_some_and(|property| {
            property.is("Identifier") && PATH_FLAVOURS.contains(&property.name().unwrap_or_default().as_ref())
        })
        && object
            .node("object")
            .is_some_and(|inner| is_bare_path(binding_of(scopes, inner)))
}

fn namespace_of(binding: Option<Binding>) -> Option<&'static str> {
    let binding = binding?;
    if binding.library == "path" {
        return None;
    }
    binding
        .name
        .as_deref()
        .is_none_or(|name| name == binding.library)
        .then_some(binding.library)
}

fn argument_at(call: Node, index: usize) -> Option<Node> {
    let arguments = call.list("arguments");
    let spread = arguments
        .iter()
        .take(index + 1)
        .any(|each| each.is_some_and(|each| each.is("SpreadElement")));
    if spread {
        None
    } else {
        arguments.get(index).copied().flatten()
    }
}

fn found(call: Node, name: String, index: Option<usize>) -> Option<PatternCall> {
    let pattern = argument_at(call, index?)?;
    Some(PatternCall { name, pattern })
}

fn direct_call<'v>(scopes: &Scopes, call: Node<'v>, callee: Node<'v>) -> Option<PatternCall<'v>> {
    let binding = binding_of(scopes, callee)?;
    let name = callee.name().unwrap_or_default().into_owned();
    if call.is("NewExpression") {
        let minimatch = binding.library == MINIMATCH && binding.name.as_deref() == Some("Minimatch");
        return if minimatch {
            found(call, format!("new {name}"), Some(0))
        } else {
            None
        };
    }
    if binding.library == "path" {
        return if binding.name.as_deref() == Some("matchesGlob") {
            found(call, name, Some(1))
        } else {
            None
        };
    }
    let index = match namespace_of(Some(binding))? {
        PICOMATCH => 0,
        _ => 1,
    };
    found(call, name, Some(index))
}

fn compiling_index(library: &str, method: &str) -> Option<usize> {
    match (library, method) {
        (MINIMATCH, "match") | (PICOMATCH, "isMatch") => Some(1),
        (MINIMATCH, "makeRe" | "filter") | (PICOMATCH, "makeRe") | (MICROMATCH, "matcher" | "makeRe") => Some(0),
        _ => None,
    }
}

fn member_call<'v>(scopes: &Scopes, text: &str, call: Node<'v>, callee: Node<'v>) -> Option<PatternCall<'v>> {
    let property = callee
        .node("property")
        .filter(|property| !callee.flag("computed") && property.is("Identifier"))?;
    let object = callee.node("object")?;
    let method = property.name().unwrap_or_default().into_owned();
    let shown = format!("{}.{method}", text_of(text, object));
    if call.is("NewExpression") {
        let minimatch = method == "Minimatch" && namespace_of(binding_of(scopes, object)) == Some(MINIMATCH);
        return if minimatch {
            found(call, format!("new {shown}"), Some(0))
        } else {
            None
        };
    }
    if method == "matchesGlob" && is_path_module(scopes, object) {
        return found(call, shown, Some(1));
    }
    let library = namespace_of(binding_of(scopes, object))?;
    let index = if library == MICROMATCH && LIST_METHODS.contains(&method.as_str()) {
        Some(1)
    } else {
        compiling_index(library, &method)
    };
    found(call, shown, index)
}

/// `patternCall`: the call compiles a glob, and which argument is the pattern.
pub fn pattern_call<'v>(scopes: &Scopes, text: &str, call: Node<'v>) -> Option<PatternCall<'v>> {
    let callee = plain(call.node("callee")?);
    if callee.is("Identifier") {
        return direct_call(scopes, call, callee);
    }
    if callee.is("MemberExpression") {
        member_call(scopes, text, call, callee)
    } else {
        None
    }
}
