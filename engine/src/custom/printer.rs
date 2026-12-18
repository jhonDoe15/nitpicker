//! `tree [--language <typescript|javascript|java|rust>] <file>`: prints the tree custom rules match against, one node per
//! line, indented by depth: the field it sits in, its kind, where it starts (line:column, columns in UTF-16 units
//! from 1, as findings give them), the scalar fields or written attributes a pattern compares, and the text of a
//! node with no child nodes. `--plugin-view` prints the tree as a WebAssembly plugin reads it instead.
use super::language::Language;
use crate::typescript::rules::support::view::{Node, Value, View};
use std::fmt::Write;

const LONGEST: usize = 60;

/// Keys every ESTree node has, left out of the line.
const PLACE_KEYS: &[&str] = &["type", "start", "end", "range", "loc"];

pub(crate) fn quoted(text: &str) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let cut = if line.chars().count() > LONGEST { line.chars().take(LONGEST - 1).collect::<String>() + "…" } else { line };
    format!("{cut:?}")
}

struct Lines(Vec<usize>);

impl Lines {
    fn of(text: &str) -> Lines {
        Lines(std::iter::once(0).chain(text.match_indices('\n').map(|(at, _)| at + 1)).collect())
    }

    fn place(&self, text: &str, byte: usize) -> String {
        let line = self.0.partition_point(|start| *start <= byte) - 1;
        let column = text.get(self.0[line]..byte).map_or(0, |before| before.encode_utf16().count());
        format!("{}:{}", line + 1, column + 1)
    }
}

fn scalar(view: &View, value: Value) -> Option<String> {
    match value {
        Value::Bool(flag) => Some(flag.to_string()),
        Value::Number(number) => Some(number.to_string()),
        Value::Text(..) => view.text(value).map(|text| quoted(&text)),
        _ => None,
    }
}

fn write_estree(node: Node, field: &str, depth: usize, (text, lines): (&str, &Lines), out: &mut String) {
    let _ = write!(out, "{}{field}{} {}", "  ".repeat(depth), node.kind(), lines.place(text, node.start() as usize));
    let mut children = Vec::new();
    let mut scalars = Vec::new();
    for (key, value) in node.fields().filter(|(key, _)| !PLACE_KEYS.contains(key)) {
        match value {
            Value::Node(index) => children.push((key.to_string(), node.view.at(index))),
            Value::List(..) => {
                let items = node.view.items(value).iter().enumerate().filter_map(|(at, item)| match item {
                    Value::Node(index) => Some((format!("{key}[{at}]"), node.view.at(*index))),
                    _ => None,
                });
                children.extend(items);
            }
            other => scalars.extend(scalar(node.view, other).map(|shown| format!("{key}={shown}"))),
        }
    }
    if !scalars.is_empty() {
        let _ = write!(out, " {}", scalars.join(" "));
    }
    if children.is_empty() {
        let _ = write!(out, " {}", quoted(text.get(node.start() as usize..node.end() as usize).unwrap_or_default()));
    }
    out.push('\n');
    for (key, child) in children {
        write_estree(child, &format!("{key}: "), depth + 1, (text, lines), out);
    }
}

fn estree(path: &str, text: &str) -> String {
    let lines = Lines::of(text);
    crate::typescript::with_parsed(path, text, |file| {
        let view = View::of(file.program, file.halves);
        let mut out = String::new();
        write_estree(view.program(), "", 0, (text, &lines), &mut out);
        out
    })
}

fn java(path: &str, text: &str) -> Result<String, String> {
    use crate::java::pmd::tree::{PmdTree, ROOT, Value as Attribute};
    let java = crate::java::Java;
    let tree = crate::engine::runner::parse_text(text, &java).ok_or("the Java grammar cannot read the file")?;
    let names = crate::java::grammar::names::escaped(text, &tree);
    let file = crate::engine::source::SourceFile { path: path.into(), text: text.to_string(), tree, names, lone_returns: Vec::new() };
    let index = crate::java::types::index::TypeIndex::default();
    let scope = crate::java::types::scope::FileScope::of(&file);
    let resolver = crate::java::types::scope::Resolver::new(&index, &file, &scope);
    let built = PmdTree::build(&file, file.tree.root_node(), &resolver);
    let mut out = String::new();
    let mut stack: Vec<(u32, usize)> = built.nodes.iter().enumerate().filter(|(_, node)| node.parent == ROOT).map(|(id, _)| (id as u32, 0)).rev().collect();
    while let Some((id, depth)) = stack.pop() {
        let node = &built.nodes[id as usize];
        let (line, column) = built.place(&file, node.start);
        let _ = write!(out, "{}{} {line}:{column}", "  ".repeat(depth), node.name);
        for (key, value) in node.attributes.iter().filter(|(key, _)| super::java::pattern::WRITTEN.contains(key)) {
            let shown = match value {
                Attribute::Text(text) => quoted(text),
                Attribute::Flag(flag) => flag.to_string(),
                Attribute::Whole(whole) => whole.to_string(),
                Attribute::Real(real) => real.to_string(),
                Attribute::List(items) => format!("[{}]", items.join(", ")),
            };
            let _ = write!(out, " {key}={shown}");
        }
        if node.children.is_empty() {
            let _ = write!(out, " {}", quoted(text.get(node.start..node.end.max(node.start)).unwrap_or_default()));
        }
        out.push('\n');
        stack.extend(node.children.iter().rev().map(|kid| (*kid, depth + 1)));
    }
    Ok(out)
}

/// The rule tree of a Rust file: each node's field, kind, place, the operators and keywords it holds, and the
/// text of a node without children.
fn rust(path: &str, text: &str) -> Result<String, String> {
    use crate::rust::tree::{ROOT, RustTree};
    let tree = crate::engine::runner::parse_text(text, &crate::rust::Rust).ok_or("the Rust grammar cannot read the file")?;
    let file = crate::engine::source::SourceFile { path: path.into(), text: text.to_string(), tree, names: Default::default(), lone_returns: Vec::new() };
    let built = RustTree::of(&file);
    let mut out = String::new();
    let mut stack: Vec<(u32, usize)> = built.nodes.iter().enumerate().filter(|(_, node)| node.parent == ROOT).map(|(id, _)| (id as u32, 0)).rev().collect();
    while let Some((id, depth)) = stack.pop() {
        let node = &built.nodes[id as usize];
        let (line, column) = built.place(text, node.start);
        let field = node.field.map_or_else(String::new, |field| format!("{field}: "));
        let _ = write!(out, "{}{field}{} {line}:{column}", "  ".repeat(depth), node.kind);
        if !node.marks.is_empty() {
            let _ = write!(out, " [{}]", node.marks);
        }
        if node.children.is_empty() {
            let _ = write!(out, " {}", quoted(built.source(text, id)));
        }
        out.push('\n');
        stack.extend(node.children.iter().rev().map(|kid| (*kid, depth + 1)));
    }
    Ok(out)
}

fn python(path: &str) -> Result<String, String> {
    use crate::python::tree::{PythonTree, ROOT};
    let parsed = crate::python::parse_file(std::path::Path::new(path), ruff_python_ast::PythonVersion::latest())?;
    let text = &parsed.text;
    let built = PythonTree::of(&parsed);
    let mut out = String::new();
    let mut stack: Vec<(u32, usize)> = built.nodes.iter().enumerate().filter(|(_, node)| node.parent == ROOT).map(|(id, _)| (id as u32, 0)).rev().collect();
    while let Some((id, depth)) = stack.pop() {
        let node = &built.nodes[id as usize];
        let (line, column) = built.place(text, node.start);
        let field = node.field.map_or_else(String::new, |field| format!("{field}: "));
        let _ = write!(out, "{}{field}{} {line}:{column}", "  ".repeat(depth), node.kind);
        if !node.marks.is_empty() {
            let _ = write!(out, " [{}]", node.marks);
        }
        if node.children.is_empty() {
            let _ = write!(out, " {}", quoted(built.source(text, id)));
        }
        out.push('\n');
        stack.extend(node.children.iter().rev().map(|kid| (*kid, depth + 1)));
    }
    Ok(out)
}

pub fn print_tree(args: &[String]) {
    let mut arguments = crate::cli::Args::new("tree", args);
    let (mut language, mut path, mut plugin_view) = (None, None, false);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--language" => {
                let name = arguments.value("--language");
                language = Some(Language::named(&name).unwrap_or_else(|| crate::cli::fail(&format!("tree: unknown language {name}"))));
            }
            "--plugin-view" => plugin_view = true,
            _ if path.is_some() => crate::cli::fail("tree: takes one file"),
            _ => path = Some(arguments.positional(argument)),
        }
    }
    let path = &arguments.required(path, "<file>");
    let lower = path.to_ascii_lowercase();
    let by_name = if lower.ends_with(".java") {
        Language::Java
    } else if lower.ends_with(".rs") {
        Language::Rust
    } else if lower.ends_with(".py") || lower.ends_with(".pyi") {
        Language::Python
    } else {
        Language::TypeScript
    };
    let language = language.unwrap_or(by_name);
    let printed = if !plugin_view && language == Language::Python {
        if !std::path::Path::new(path).exists() {
            crate::cli::fail(&format!("cannot read {path}"));
        }
        python(path)
    } else {
        let Some(text) = crate::engine::source::read_text(std::path::Path::new(path)) else { crate::cli::fail(&format!("cannot read {path}")) };
        match (plugin_view, language) {
            (true, Language::Rust | Language::Python) => Err("--plugin-view reads TypeScript, JavaScript and Java files".to_string()),
            (true, language) => super::plugin::rules::view::plugin_view(path, &text, language == Language::Java),
            (false, Language::Java) => java(path, &text),
            (false, Language::Rust) => rust(path, &text),
            (false, Language::Python) => unreachable!(),
            (false, _) => Ok(estree(path, &text)),
        }
    };
    match printed {
        Ok(tree) => print!("{tree}"),
        Err(problem) => {
            eprintln!("{path}: {problem}");
            std::process::exit(crate::cli::args::CHECK_FAILED);
        }
    }
}
