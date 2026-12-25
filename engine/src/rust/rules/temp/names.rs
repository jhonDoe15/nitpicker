//! The name a temp path is built from, read as text that is the same in two tests exactly when the path is: literals,
//! constants, the process id, and the values the callers give the parameters. Anything else (a counter, the clock, a
//! random or unknown call) leaves the name unread.
use crate::rust::rules::support::{View, arguments, callee, receiver};
use std::collections::HashMap;

/// Methods that give the same result for the same input.
const PURE: &[&str] = &[
    "file_stem",
    "file_name",
    "and_then",
    "to_str",
    "unwrap_or",
    "unwrap",
    "expect",
    "replace",
    "to_string",
    "to_owned",
    "to_string_lossy",
    "into_owned",
    "as_str",
    "len",
    "display",
    "join",
    "trim",
];
/// Constructors that hold what they are given.
const MAKES: &[&str] = &["Path::new", "PathBuf::from", "String::from"];
const DEPTH: usize = 6;

/// The values the parameters of the function being read have, by name.
pub type Bound = HashMap<String, String>;

/// Whether a function is outside every `impl` and `trait`, so a bare call by its name reaches it.
fn free(view: &View, function: u32) -> bool {
    let mut at = view.parent(function);
    while let Some(outer) = at {
        if matches!(view.kind(outer), "impl_item" | "trait_item") {
            return false;
        }
        at = view.parent(outer);
    }
    true
}

pub struct Names<'v, 'f> {
    pub view: &'v View<'f>,
    pub functions: HashMap<&'f str, u32>,
}

impl<'v, 'f> Names<'v, 'f> {
    pub fn new(view: &'v View<'f>) -> Names<'v, 'f> {
        let mut functions = HashMap::new();
        let mut twice = Vec::new();
        for item in view
            .all()
            .filter(|node| view.kind(*node) == "function_item" && free(view, *node))
        {
            let Some(name) = view.field(item, "name").map(|name| view.text(name)) else {
                continue;
            };
            if functions.insert(name, item).is_some() {
                twice.push(name);
            }
        }
        functions.retain(|name, _| !twice.contains(name));
        Names { view, functions }
    }

    /// The last `let` of `name` in `function` that ends before `before`; a `let mut` may change, so it gives nothing.
    pub fn value_of(&self, function: u32, name: &str, before: usize) -> Option<u32> {
        let view = self.view;
        let lets = view
            .below(function)
            .filter(|node| view.kind(*node) == "let_declaration" && view.nodes[*node as usize].end <= before);
        let named = lets.filter(|node| {
            view.field(*node, "pattern")
                .is_some_and(|pattern| view.text(pattern) == name)
        });
        let last = named.last().filter(|node| {
            !view
                .children(*node)
                .iter()
                .any(|child| view.kind(*child) == "mutable_specifier")
        });
        last.and_then(|node| view.field(node, "value"))
    }

    /// The text of the value of `node`, when it is fixed by the parameters in `bound`.
    pub fn read(&self, function: u32, node: u32, bound: &Bound, depth: usize) -> Option<String> {
        let view = self.view;
        if depth > DEPTH {
            return None;
        }
        let next = |inner: u32| self.read(function, inner, bound, depth + 1);
        match view.kind(node) {
            "string_literal" | "raw_string_literal" | "integer_literal" | "char_literal" | "boolean_literal" => {
                Some(view.text(node).to_string())
            }
            "reference_expression" => next(view.field(node, "value")?),
            "identifier" => {
                let name = view.text(node);
                if let Some(value) = bound.get(name) {
                    return Some(value.clone());
                }
                match self.value_of(function, name, view.nodes[node as usize].start) {
                    Some(value) => next(value),
                    None => name
                        .chars()
                        .all(|c| c.is_ascii_uppercase() || c == '_' || c.is_ascii_digit())
                        .then(|| name.to_string()),
                }
            }
            "macro_invocation"
                if view
                    .field(node, "macro")
                    .is_some_and(|name| matches!(view.text(name), "env" | "concat")) =>
            {
                Some(view.text(node).to_string())
            }
            "macro_invocation" => self.format(function, node, bound, depth),
            "call_expression" => self.call(function, node, bound, depth),
            "closure_expression" => Some(view.text(node).to_string()),
            _ => None,
        }
    }

    fn call(&self, function: u32, call: u32, bound: &Bound, depth: usize) -> Option<String> {
        let view = self.view;
        let text = view.text(call);
        if text.ends_with("process::id()") {
            return Some("pid".to_string());
        }
        let name = callee(view, call)?;
        let given = arguments(view, call);
        let made = view
            .field(call, "function")
            .map(|named| view.text(named))
            .filter(|path| MAKES.contains(path));
        if let (Some(path), [only]) = (made, given.as_slice()) {
            return Some(format!("{path}({})", self.read(function, *only, bound, depth + 1)?));
        }
        if let Some(on) = receiver(view, call) {
            let on = self.read(function, on, bound, depth + 1)?;
            let given: Option<Vec<String>> = given
                .iter()
                .map(|each| self.read(function, *each, bound, depth + 1))
                .collect();
            let given = given?.join(",");
            return PURE.contains(&name).then(|| format!("{on}.{name}({given})"));
        }
        let bare = view
            .field(call, "function")
            .is_some_and(|named| view.kind(named) == "identifier");
        let item = *self.functions.get(name).filter(|_| bare && given.is_empty())?;
        self.fixed_body(item, depth).map(|_| format!("{name}()"))
    }

    /// The value of a body that is `let`s and one expression, each of them readable.
    fn fixed_body(&self, item: u32, depth: usize) -> Option<String> {
        let view = self.view;
        let body = view.field(item, "body")?;
        let (last, before) = view.children(body).split_last()?;
        if before
            .iter()
            .any(|statement| view.kind(*statement) != "let_declaration")
        {
            return None;
        }
        self.read(item, *last, &Bound::new(), depth + 1)
    }

    /// `format!("..{a}..{}", b)`: the template with what each placeholder stands for.
    fn format(&self, function: u32, node: u32, bound: &Bound, depth: usize) -> Option<String> {
        let view = self.view;
        if view.field(node, "macro").is_none_or(|name| view.text(name) != "format") {
            return None;
        }
        let parts: Vec<u32> = view
            .below(node)
            .filter(|inner| view.kind(*inner) == "string_literal")
            .take(1)
            .collect();
        let template = *parts.first()?;
        let holder = view.parent(template)?;
        let mut read = view.text(template).to_string();
        for part in view
            .children(holder)
            .iter()
            .copied()
            .skip_while(|child| *child != template)
            .skip(1)
        {
            read.push('|');
            read.push_str(&self.read(function, part, bound, depth + 1)?);
        }
        for name in view
            .text(template)
            .split('{')
            .skip(1)
            .filter_map(|piece| piece.split(['}', ':']).next())
        {
            if name.is_empty() || name.starts_with(|c: char| c.is_ascii_digit()) {
                continue;
            }
            let value = match bound.get(name) {
                Some(value) => value.clone(),
                None => match self.value_of(function, name, view.nodes[node as usize].start) {
                    Some(value) => self.read(function, value, bound, depth + 1)?,
                    None => return None,
                },
            };
            read.push_str(&format!("|{name}={value}"));
        }
        Some(read)
    }
}
