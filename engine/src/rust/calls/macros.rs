use super::sites::{Found, Reached, Site, binds, callee, reached};
use super::values;
use crate::context::calls::{Argument, Call, Use};
use crate::engine::source::{SourceFile, parent, walk};
use crate::rust::Rust;
use tree_sitter::Node;

const DEEPEST_NESTING: usize = 16;

const WITHOUT_CALLS: &[&str] = &[
    "allow", "cfg", "cfg_attr", "deny", "derive", "doc", "expect", "feature", "inline", "must_use", "path", "test",
    "warn",
];

const EXPRESSIONS: &[&str] = &[
    "assert",
    "assert_eq",
    "assert_ne",
    "dbg",
    "debug",
    "debug_assert",
    "debug_assert_eq",
    "debug_assert_ne",
    "eprint",
    "eprintln",
    "error",
    "format",
    "format_args",
    "info",
    "json",
    "panic",
    "matches",
    "print",
    "println",
    "todo",
    "trace",
    "unreachable",
    "vec",
    "warn",
    "write",
    "writeln",
];

fn silent(site: &Site, tree: Node) -> bool {
    parent(tree)
        .filter(|above| above.kind() == "attribute")
        .is_some_and(|attribute| {
            let written = site.file.text_of(attribute);
            WITHOUT_CALLS.contains(&super::declared::last_segment(written))
        })
}

fn wrapped(name: &str, inner: &str) -> String {
    match inner.split_once(',').filter(|_| name == "matches") {
        Some((value, pattern)) => {
            let pattern = pattern.trim().trim_end_matches(',');
            format!("fn __wrapped() {{ match __macro({value}) {{ {pattern} => {{}} _ => {{}} }} }}")
        }
        None => format!("fn __wrapped() {{ __macro({inner}); }}"),
    }
}

struct Scan<'a, 'f> {
    site: &'a Site<'a>,
    anchor: Node<'f>,
    found: &'a mut Found,
}

fn words(scan: &mut Scan, file: &SourceFile, tree: Node) {
    let mut after_dot = false;
    let mut names = Vec::new();
    walk(tree, |node| {
        let text = file.text_of(node);
        let separator = node.next_sibling().filter(|next| file.text_of(*next) == "::");
        let turbofish = |it: Node| {
            it.next_sibling()
                .is_some_and(|next| file.text_of(next).starts_with('<'))
        };
        let path = separator.is_some_and(|it| !turbofish(it));
        let local = || values::visible(scan.site.file, scan.anchor, text);
        if node.kind() == "identifier" && !after_dot && !path && scan.site.table.names.contains(text) && !local() {
            names.push(text.to_string());
        }
        if node.child_count() == 0 {
            after_dot = text == ".";
        }
    });
    for name in names {
        scan.site.refuse(scan.found, &name, "named in a macro");
    }
}

fn parsed(path: &str, name: &str, inner: &str) -> Option<SourceFile> {
    let text = wrapped(name, inner);
    let tree = crate::engine::runner::parse_text(&text, &Rust)?;
    (!tree.root_node().has_error() && crate::engine::guard::within_limit(&tree)).then(|| SourceFile {
        path: path.to_string(),
        text,
        tree,
        names: Default::default(),
        lone_returns: Vec::new(),
        above: Default::default(),
        patterns: Default::default(),
    })
}

fn literals(file: &SourceFile, call: Node) -> Vec<Argument> {
    let arguments = call
        .child_by_field_name("arguments")
        .map(values::listed)
        .unwrap_or_default();
    let read = |argument: &Node| match values::literal(file, *argument) {
        Some(value) => Argument::Constant { value: value.into() },
        None => Argument::Opaque,
    };
    arguments.iter().map(read).collect()
}

fn path_use(scan: &mut Scan, file: &SourceFile, path: Node, row: usize) {
    let site = scan.site;
    let written = file.text_of(path);
    let name = written.rsplit("::").next().unwrap_or_default();
    let bare = path.kind() == "identifier";
    let local = bare && (values::visible(site.file, scan.anchor, name) || values::visible(file, path, name));
    if !site.table.names.contains(name) || local || binds(path) {
        return;
    }
    let call = callee(path);
    let functions = match reached(site, scan.anchor, written) {
        Reached::Functions(functions) => functions,
        Reached::Elsewhere => return,
        Reached::Unknown => {
            site.refuse(scan.found, name, "a use of it does not resolve");
            return;
        }
    };
    for at in functions {
        let Some(call) = call else {
            scan.found.refused.push((at, "used as a value"));
            continue;
        };
        let record = Call {
            file: site.unit.relative.clone(),
            line: row + path.start_position().row + 1,
            caller: site.caller(scan.anchor),
            test: site.tested(scan.anchor),
            args: literals(file, call),
            uses: vec![Use::Opaque],
            catch: None,
            awaited: false,
            apart: false,
        };
        scan.found.calls.push((at, record));
    }
}

fn invocation(scan: &mut Scan, file: &SourceFile, tree: Node, row: usize, depth: usize) {
    let invoked = parent(tree).filter(|above| above.kind() == "macro_invocation");
    let written = invoked.and_then(|invoked| invoked.child_by_field_name("macro"));
    let name = written.map_or("", |it| file.text_of(it).rsplit("::").next().unwrap_or_default());
    let text = file.text_of(tree);
    let inside = text.get(1..text.len().saturating_sub(1)).unwrap_or_default();
    let inner = (EXPRESSIONS.contains(&name) && depth < DEEPEST_NESTING)
        .then(|| parsed(&scan.site.file.path, name, inside))
        .flatten();
    let Some(inner) = inner else {
        words(scan, file, tree);
        return;
    };
    let row = row + tree.start_position().row;
    let mut paths = Vec::new();
    let mut nested = Vec::new();
    walk(inner.tree.root_node(), |node| {
        let above = parent(node);
        let part = above.is_some_and(|it| matches!(it.kind(), "scoped_identifier" | "function_item"));
        let invoked = above.is_some_and(|it| it.kind() == "macro_invocation");
        match node.kind() {
            "identifier" | "scoped_identifier" if !part && !invoked && !quoted(node) => paths.push(node),
            "token_tree" if invoked => nested.push(node),
            _ => {}
        }
    });
    for path in paths {
        path_use(scan, &inner, path, row);
    }
    for tree in nested {
        invocation(scan, &inner, tree, row, depth + 1);
    }
}

fn quoted(node: Node) -> bool {
    std::iter::successors(parent(node), |at| parent(*at)).any(|at| at.kind() == "token_tree")
}

pub fn of(site: &Site, tree: Node, found: &mut Found) {
    if silent(site, tree) {
        return;
    }
    invocation(
        &mut Scan {
            site,
            anchor: tree,
            found,
        },
        site.file,
        tree,
        0,
        0,
    );
}
