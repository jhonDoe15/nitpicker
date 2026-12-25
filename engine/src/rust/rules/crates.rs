//! What the built-in Rust rules ask the crate model: the canonical path of a node of the file's tree (a call names its
//! function, a macro call its macro, a path, a type or a name used as a value itself), and the version of a dependency
//! of the file's package. The lookups of a file are kept for the rules that check it, the way the binding facts are.
use crate::engine::source::SourceFile;
use crate::rust::crates::{Cache, Model, Scope, of_items};
use crate::rust::rules::support::{View, bound, declaration};
use crate::rust::tree::RustTree;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

#[cfg(test)]
mod tests;

struct Kept {
    tree: Rc<RustTree>,
    path: String,
    cache: Rc<Cache>,
}

thread_local! {
    static LAST: RefCell<Option<Kept>> = const { RefCell::new(None) };
}

/// The lookups of a file, shared by the rules that check it: the tree and the path of the file decide whose they are.
fn cache(file: &SourceFile) -> Rc<Cache> {
    let tree = RustTree::shared(file);
    LAST.with(|last| {
        let mut last = last.borrow_mut();
        if let Some(kept) = last
            .as_ref()
            .filter(|kept| Rc::ptr_eq(&kept.tree, &tree) && kept.path == file.path)
        {
            return kept.cache.clone();
        }
        let cache = Rc::new(Cache::default());
        *last = Some(Kept {
            tree,
            path: file.path.clone(),
            cache: cache.clone(),
        });
        cache
    })
}

pub(in crate::rust) fn model_of(file: &SourceFile) -> Model<'_> {
    Model::with_cache(file, cache(file))
}

/// The canonical path of the node `id` of the view's tree, `None` for what the model cannot place: a local variable,
/// a generic parameter, a `select!` branch binding, a method of a value, `Self`, a name a definition, an alias or a
/// pattern gives, and any node that is not a call, a macro call, a path, a type or a name. A node with a counterpart in
/// the file's tree is asked as that node; a node inside a macro's arguments is asked by its written text, in the scope
/// of the macro's token tree.
pub fn resolved(view: &View, id: u32) -> Option<String> {
    let written = written(view, id)?;
    let first = written.split("::").next().unwrap_or(written);
    if declaration(view, id, written).is_some() || branch_binds(view, id, written) || generic(view, id, first) {
        return None;
    }
    let (start, end) = (view.nodes[id as usize].start, view.nodes[id as usize].end);
    let node = view.file.tree.root_node().named_descendant_for_byte_range(start, end)?;
    let model = model_of(view.file);
    let blocks = macro_blocks(view, id, written);
    if blocks.is_empty() && node.start_byte() == start && node.end_byte() == end {
        model.resolve(node)
    } else {
        model.resolve_written_in(node, written, &blocks)
    }
}

/// The scopes of the blocks around the node inside the arguments of a macro, innermost first. The model reads those
/// arguments as tokens, so it does not see the items and imports of such a block.
fn macro_blocks(view: &View, id: u32, written: &str) -> Vec<Scope> {
    let outer: Vec<u32> = std::iter::successors(view.parent(id), |inner| view.parent(*inner)).collect();
    let arguments = outer
        .iter()
        .rposition(|node| view.kind(*node) == "macro_invocation")
        .unwrap_or_default();
    let blocks = outer[..arguments].iter().filter(|node| view.kind(**node) == "block");
    let item = |id: &u32| {
        (
            view.kind(*id),
            view.text(*id),
            view.field(*id, "name").map(|name| view.text(name)),
        )
    };
    blocks
        .map(|block| of_items(view.children(*block).iter().map(item), written.contains("::")))
        .collect()
}

/// `resolved` for a node of a type path, which no local variable can name.
pub(in crate::rust) fn resolved_type<'f>(view: &View<'f>, model: &Model<'f>, id: u32) -> Option<String> {
    let (node, written) = type_path(view, id)?;
    model.resolve_type_in(node, written, &macro_blocks(view, id, written))
}

pub(in crate::rust) fn definition<'f>(view: &View<'f>, model: &Model<'f>, id: u32) -> Option<(PathBuf, String)> {
    let path = if view.kind(id) == "generic_type" {
        view.field(id, "type")?
    } else {
        id
    };
    let (node, written) = type_path(view, path)?;
    model.definition(node, written, &macro_blocks(view, path, written))
}

fn type_path<'f>(view: &View<'f>, id: u32) -> Option<(tree_sitter::Node<'f>, &'f str)> {
    let written = written(view, id)?;
    let first = written.split("::").next().unwrap_or(written);
    if generic(view, id, first) {
        return None;
    }
    let (start, end) = (view.nodes[id as usize].start, view.nodes[id as usize].end);
    Some((
        view.file.tree.root_node().named_descendant_for_byte_range(start, end)?,
        written,
    ))
}

/// The canonical path of the item whose name is the node `id`.
pub(in crate::rust) fn resolved_type_name<'f>(view: &View<'f>, model: &Model<'f>, id: u32) -> Option<String> {
    let (start, end) = (view.nodes[id as usize].start, view.nodes[id as usize].end);
    let node = view.file.tree.root_node().named_descendant_for_byte_range(start, end)?;
    model.resolve_type(node, view.text(id))
}

/// The text a node names as a use of a path: the function of a call, the macro of a macro call, a path, a type or a
/// name used as a value as it is written. A name that a definition or a binding gives (`fn sleep`, `as sleep`, a `let`
/// pattern) names no path, so it has none.
fn written<'v>(view: &View<'v>, id: u32) -> Option<&'v str> {
    match view.kind(id) {
        "call_expression" => Some(view.text(view.field(id, "function")?)),
        "macro_invocation" => Some(view.text(view.field(id, "macro")?)),
        "identifier" | "type_identifier" if names_a_binding(view, id) => None,
        "identifier" | "type_identifier" | "scoped_identifier" | "scoped_type_identifier" => Some(view.text(id)),
        _ => None,
    }
}

/// Whether the identifier names a definition, an alias or a pattern's binding, not a use. A struct literal's type is a
/// use, and a path's last segment is part of the path, which is asked instead.
fn names_a_binding(view: &View, id: u32) -> bool {
    let named = view.parent(id).is_some_and(|outer| {
        let definition = view.field(outer, "name") == Some(id) && view.kind(outer) != "struct_expression";
        definition || view.field(outer, "alias") == Some(id)
    });
    named || in_pattern(view, id)
}

/// Whether the node is part of a pattern: the pattern of a `let`, `for`, `match` arm, parameter or `select!` branch, or
/// the parameters of a closure.
fn in_pattern(view: &View, id: u32) -> bool {
    let mut at = id;
    while let Some(outer) = view.parent(at) {
        if view.field(outer, "pattern") == Some(at) || view.kind(outer) == "closure_parameters" {
            return true;
        }
        at = outer;
    }
    false
}

/// Whether the node lies in the handler of a `select!` branch whose pattern binds the name.
fn branch_binds(view: &View, id: u32, name: &str) -> bool {
    let mut at = view.parent(id);
    while let Some(outer) = at {
        let binds = view
            .field(outer, "pattern")
            .is_some_and(|pattern| bound(view, pattern).iter().any(|found| found == name));
        if view.kind(outer) == "select_branch" && binds && within(view, view.field(outer, "value"), id) {
            return true;
        }
        at = view.parent(outer);
    }
    false
}

/// Whether `inner` lies in the text of `outer`.
fn within(view: &View, outer: Option<u32>, inner: u32) -> bool {
    outer.is_some_and(|outer| {
        let (outer, inner) = (&view.nodes[outer as usize], &view.nodes[inner as usize]);
        outer.start <= inner.start && inner.end <= outer.end
    })
}

/// Whether a generic parameter of an item around the node has the name: such a parameter shadows an import of it.
fn generic(view: &View, id: u32, name: &str) -> bool {
    let mut at = view.parent(id);
    while let Some(item) = at {
        let named = view.field(item, "type_parameters").is_some_and(|params| {
            view.children(params).iter().any(|param| {
                let name_of = view
                    .field(*param, "left")
                    .or_else(|| view.field(*param, "name"))
                    .unwrap_or(*param);
                view.text(name_of) == name
            })
        });
        if named {
            return true;
        }
        at = view.parent(item);
    }
    false
}

/// The version of a dependency of the file's package: the one `Cargo.lock` holds, else the manifest's requirement.
/// `None` when the package does not depend on it or its version is not known.
pub fn dependency(view: &View, name: &str) -> Option<String> {
    model_of(view.file).dependency(name)?.version.clone()
}

/// The major and minor numbers of a version as a manifest or a lock file writes it: `0.8.4`, `0.8`, `^0.7` and `=0.7.5`
/// give `(0, 8)`, `(0, 8)`, `(0, 7)` and `(0, 7)`. A range, a wildcard or a version without a minor gives `None`.
pub fn major_minor(version: &str) -> Option<(u64, u64)> {
    let version = version.trim();
    if version.contains(|letter: char| letter.is_whitespace() || matches!(letter, ',' | '<' | '>' | '*' | '|')) {
        return None;
    }
    let mut parts = version.trim_start_matches(['^', '=', '~']).split('.');
    Some((parts.next()?.parse().ok()?, parts.next()?.parse().ok()?))
}
