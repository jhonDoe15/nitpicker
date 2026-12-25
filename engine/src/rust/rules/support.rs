//! What the built-in Rust rules share: the file's `RustTree` with its text, where test code starts, calls by name,
//! names a node reads, and findings. The rules read the tree, not tree-sitter's nodes, so each of them sees into the
//! arguments of `println!(..)`, `vec![..]` or `assert!(..)` without asking for it.
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::bindings::Bindings;
use crate::rust::bindings::scopes::{binds, pattern_of};
use crate::rust::tree::RustTree;
use std::rc::Rc;

/// Kinds that open a loop body or an iteration callback.
pub const LOOPS: &[&str] = &["for_expression", "while_expression", "loop_expression"];

/// Iterator adapters whose closure runs once per element.
pub const PER_ELEMENT: &[&str] = &[
    "for_each",
    "map",
    "filter",
    "filter_map",
    "flat_map",
    "find",
    "find_map",
    "any",
    "all",
    "position",
    "try_for_each",
    "fold",
    "inspect",
    "take_while",
    "skip_while",
    "map_while",
    "partition",
    "retain",
];

/// A file with its tree, shared with the other rules that check the file. It derefs to the tree, so a rule asks it
/// for `kind`, `parent`, `children`, `field` and `below` of a node id, and for the node's `text`.
pub struct View<'f> {
    pub file: &'f SourceFile,
    tree: Rc<RustTree>,
}

impl<'f> View<'f> {
    pub fn of(file: &'f SourceFile) -> View<'f> {
        View {
            file,
            tree: RustTree::shared(file),
        }
    }

    pub fn apart(file: &'f SourceFile) -> View<'f> {
        View {
            file,
            tree: Rc::new(RustTree::of(file)),
        }
    }

    pub fn text(&self, id: u32) -> &'f str {
        self.tree.source(&self.file.text, id)
    }

    /// Every node of the file, in document order.
    pub fn all(&self) -> std::ops::RangeInclusive<u32> {
        self.below(0)
    }

    /// The binding facts of the file: declared-type hints, where `let` values are alive,
    /// the body around a node and the loop around it. Built once per file and shared by every rule that checks it, like the tree.
    pub fn bindings(&self) -> Rc<Bindings> {
        Bindings::shared(self, &self.tree)
    }
}

impl std::ops::Deref for View<'_> {
    type Target = RustTree;
    fn deref(&self) -> &RustTree {
        &self.tree
    }
}

/// Whether the file is test code by its name: `tests.rs`, `test.rs`, `*_test.rs` or `*_tests.rs`. Folders are not
/// read, since the path may lie under any folder; callers leave out `tests/` and `benches/` themselves.
fn test_path(path: &str) -> bool {
    let name = path.rsplit(['/', '\\']).next().unwrap_or_default();
    matches!(name, "tests.rs" | "test.rs") || name.ends_with("_test.rs") || name.ends_with("_tests.rs")
}

/// The text of the attributes written right before an item; the tree holds no comments to skip between them.
pub fn attributes<'f>(view: &View<'f>, item: u32) -> Vec<&'f str> {
    let Some(holder) = view.parent(item) else {
        return Vec::new();
    };
    let siblings = view.children(holder);
    let at = siblings.iter().position(|sibling| *sibling == item).unwrap_or_default();
    siblings[..at]
        .iter()
        .rev()
        .take_while(|sibling| view.kind(**sibling) == "attribute_item")
        .map(|sibling| view.text(*sibling))
        .collect()
}

/// Whether the node sits in test code: a test file, or an item marked `#[test]` or `#[cfg(test)]`.
pub fn in_test(view: &View, node: u32) -> bool {
    test_path(&view.file.path) || test_item(view, node).is_some()
}

/// The outermost item around a node marked `#[test]` or `#[cfg(test)]`.
pub fn test_item(view: &View, node: u32) -> Option<u32> {
    let mut found = None;
    let mut at = Some(node);
    while let Some(item) = at {
        if matches!(view.kind(item), "function_item" | "mod_item" | "impl_item")
            && crate::rust::is_test(&attributes(view, item))
        {
            found = Some(item);
        }
        at = view.parent(item);
    }
    found
}

/// Whether Cargo builds the file for tests or benchmarks only: it is in a `tests` or `benches` folder of a package.
pub fn in_test_folder(path: &str) -> bool {
    let folders: Vec<&str> = path.split(['/', '\\']).collect();
    let last = folders
        .iter()
        .rev()
        .skip(1)
        .find(|folder| matches!(**folder, "tests" | "benches" | "src"));
    last.is_some_and(|folder| *folder != "src")
}

/// The name a call calls: the method of `a.b(..)`, the last part of `a::b(..)` or the function of `b(..)`.
pub fn callee<'f>(view: &View<'f>, call: u32) -> Option<&'f str> {
    let function = view.field(call, "function")?;
    let named = |inner: u32| match view.kind(inner) {
        "field_expression" => view.field(inner, "field").map(|field| view.text(field)),
        "scoped_identifier" => view.field(inner, "name").map(|name| view.text(name)),
        _ => Some(view.text(inner)),
    };
    match view.kind(function) {
        "field_expression" | "scoped_identifier" | "identifier" => named(function),
        "generic_function" => view.field(function, "function").and_then(named),
        _ => None,
    }
}

/// The receiver of a method call `a.b(..)`.
pub fn receiver(view: &View, call: u32) -> Option<u32> {
    let function = view.field(call, "function")?;
    let function = if view.kind(function) == "generic_function" {
        view.field(function, "function")?
    } else {
        function
    };
    (view.kind(function) == "field_expression")
        .then(|| view.field(function, "value"))
        .flatten()
}

/// The argument expressions of a call.
pub fn arguments(view: &View, call: u32) -> Vec<u32> {
    view.field(call, "arguments")
        .map(|list| view.children(list).to_vec())
        .unwrap_or_default()
}

/// Whether a node reads a name: an identifier with that text anywhere in it, macro arguments included.
pub fn reads(view: &View, node: u32, name: &str) -> bool {
    view.below(node)
        .any(|inner| view.kind(inner) == "identifier" && view.text(inner) == name)
}

/// The names a pattern binds, without the constructors and paths it names or the guard of a `match` arm.
pub fn bound(view: &View, pattern: u32) -> Vec<String> {
    let guard = view
        .field(pattern, "condition")
        .filter(|_| view.kind(pattern) == "match_pattern");
    let guarded = guard.map(|guard| view.below(guard));
    let inner = view
        .below(pattern)
        .filter(|inner| guarded.as_ref().is_none_or(|guard| !guard.contains(inner)));
    inner
        .filter(|inner| binds(view, *inner))
        .map(|inner| view.text(inner).to_string())
        .collect()
}

/// The text of a node with a leading `&`, `&mut` or `*` and `.iter()`-like calls taken off: the collection a
/// scan or loop walks.
pub fn collection<'f>(view: &View<'f>, node: u32) -> &'f str {
    let mut at = node;
    loop {
        match view.kind(at) {
            "reference_expression" | "unary_expression" | "parenthesized_expression" => {
                match view.children(at).last() {
                    Some(inner) => at = *inner,
                    None => break,
                }
            }
            "call_expression"
                if matches!(
                    callee(view, at),
                    Some("iter" | "iter_mut" | "into_iter" | "values" | "keys" | "clone")
                ) && arguments(view, at).is_empty() =>
            {
                match receiver(view, at) {
                    Some(inner) => at = inner,
                    None => break,
                }
            }
            _ => break,
        }
    }
    view.text(at)
}

/// Every call in a node, itself included, in document order.
pub fn calls(view: &View, node: u32) -> Vec<u32> {
    view.below(node)
        .filter(|inner| view.kind(*inner) == "call_expression")
        .collect()
}

/// Reports a finding at the start of a node: its offset is the file's, inside a macro argument too.
pub fn report(view: &View, node: u32, rule: &str, message: String, out: &mut Vec<Finding>) {
    let (line, column) = view.place(&view.file.text, view.nodes[node as usize].start);
    out.push(Finding {
        file: view.file.path.clone(),
        line,
        column,
        rule: rule.to_string(),
        message,
        symbol: None,
        priority: None,
        arguments: None,
        end: None,
    });
}

/// Where a name a node reads comes from.
pub enum Origin {
    /// A parameter of the function.
    Parameter,
    /// A `let`, `if let`, `while let`, `for`, `match` or closure parameter, with the value it was taken from (for a
    /// closure parameter: what the closure's method is called on).
    Value(u32),
    Unknown,
}

/// The function item around a node, closures passed over.
pub fn outer_function(view: &View, node: u32) -> Option<u32> {
    let mut at = Some(node);
    while let Some(item) = at {
        if view.kind(item) == "function_item" {
            return Some(item);
        }
        at = view.parent(item);
    }
    None
}

pub fn holder_value(view: &View, holder: u32) -> Option<u32> {
    let grandparent = |node: u32| view.parent(node).and_then(|outer| view.parent(outer));
    match view.kind(holder) {
        "let_declaration" | "let_condition" | "for_expression" => view.field(holder, "value"),
        "match_arm" => grandparent(holder).and_then(|outer| view.field(outer, "value")),
        "closure_parameters" => grandparent(holder)
            .filter(|list| view.kind(*list) == "arguments")
            .and_then(|list| view.parent(list))
            .and_then(|call| receiver(view, call)),
        _ => None,
    }
}

/// The node that last binds `name` where `used` can read it, in the function around `used`: the function's
/// `parameter`, or the `let`, `if let`, `while let`, `for`, `match` arm or closure parameters whose pattern binds it.
/// Rules read the declared type from it; `origin` reads the value.
pub fn declaration(view: &View, used: u32, name: &str) -> Option<u32> {
    let function = outer_function(view, used)?;
    let at = view.nodes[used as usize].start;
    let mut found = None;
    for node in view
        .below(function)
        .filter(|node| view.nodes[*node as usize].start < at)
    {
        let Some((holder, pattern, scope)) = pattern_of(view, node) else {
            continue;
        };
        if scope.contains(&at)
            && view
                .below(pattern)
                .any(|inner| view.text(inner) == name && binds(view, inner))
        {
            let closure = view
                .parent(holder)
                .filter(|list| view.kind(*list) == "closure_parameters");
            found = closure.or(Some(holder));
        }
    }
    found
}

/// Where the binding of `name` that `used` reads gets its value.
pub fn origin(view: &View, used: u32, name: &str) -> Origin {
    match declaration(view, used, name) {
        Some(holder) if view.kind(holder) == "parameter" => Origin::Parameter,
        Some(holder) => holder_value(view, holder).map_or(Origin::Unknown, Origin::Value),
        None => Origin::Unknown,
    }
}

/// Whether the name `at` reads is bound to a value taken inside `scope`, so a loop whose body or node is `scope`
/// gets a new one on each pass; a parameter or a binding before the loop is the same on every pass.
pub fn bound_within(view: &View, scope: u32, at: u32, name: &str) -> bool {
    let Origin::Value(value) = origin(view, at, name) else {
        return false;
    };
    let (scope, value) = (&view.nodes[scope as usize], &view.nodes[value as usize]);
    value.start >= scope.start && value.end <= scope.end
}
