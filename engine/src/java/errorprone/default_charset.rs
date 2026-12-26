//! DefaultCharset: readers, writers and conversions that fall back to the platform charset.
use super::Context;
use super::consts::{Const, constant};
use super::fixes::Fix;
use super::shape::{arguments, preferred};
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::source::{children, parent, walk};
use crate::java::types::model::Type;
use std::fmt::Write as _;
use tree_sitter::Node;

const MESSAGE: &str = "Implicit use of the platform default charset, which can result in differing behaviour between JVM executions or incorrect behavior if the encoding of the data source doesn't match expectations.";
const CHARSETS: [&str; 2] = ["UTF_8", "Charset.defaultCharset()"];

fn constructor_of(context: &Context, node: Node, class: &str, shapes: &[&[&str]]) -> bool {
    if node.kind() != "object_creation_expression" || children(node).iter().any(|part| part.kind() == "class_body") {
        return false;
    }
    let simple = class.rsplit('.').next().unwrap_or(class);
    if node
        .child_by_field_name("type")
        .is_none_or(|written| !context.text(written).ends_with(simple))
    {
        return false;
    }
    let Some((call, formals)) = context.resolver.call_formals(node) else {
        return false;
    };
    if call.declaring != class {
        return false;
    }
    let names: Vec<String> = formals.iter().map(Type::name).collect();
    shapes
        .iter()
        .any(|shape| shape.len() == names.len() && shape.iter().zip(&names).all(|(want, have)| want == have))
}

fn append_charsets(tree: Node, select_end: usize) -> Vec<Fix> {
    let args = arguments(tree);
    CHARSETS
        .iter()
        .map(|charset| match args.last() {
            None => Fix::replace(select_end, tree.end_byte(), format!("({charset})")),
            Some(last) => Fix::new().insert(last.end_byte(), format!(", {charset}")),
        })
        .map(super::fixes::Fix::with_imports)
        .collect()
}

fn is_string(context: &Context, node: Node) -> bool {
    matches!(context.resolver.type_of(node), Some(Type::Class(name, _)) if context.resolver.index.is_subtype(&name, "java.lang.String"))
}

fn is_file(context: &Context, node: Node) -> bool {
    matches!(context.resolver.type_of(node), Some(Type::Class(name, _)) if context.resolver.index.is_subtype(&name, "java.io.File"))
}

fn is_ascii_constant(context: &Context, node: Node) -> bool {
    context
        .resolver
        .constant_string(node)
        .is_some_and(|value| value.is_ascii())
        || matches!(constant(context, node), Some(Const::Str(value)) if value.is_ascii())
}

pub fn is_ascii_constant_bytes(context: &Context, node: Node) -> bool {
    node.kind() == "method_invocation"
        && node
            .child_by_field_name("name")
            .is_some_and(|name| context.text(name) == "getBytes")
        && node
            .child_by_field_name("object")
            .is_some_and(|object| is_ascii_constant(context, object))
        && arguments(node).is_empty()
        && context.resolver.matches_sig(node, "java.lang.String#getBytes()")
}

fn to_path(context: &Context, arg: Node) -> Option<String> {
    let text = context.text(arg);
    if is_string(context, arg) {
        Some(format!("Paths.get({text})"))
    } else {
        is_file(context, arg).then(|| format!("{text}.toPath()"))
    }
}

fn to_file(context: &Context, arg: Node) -> Option<String> {
    let text = context.text(arg);
    if is_string(context, arg) {
        Some(format!("new File({text})"))
    } else {
        is_file(context, arg).then(|| text.to_string())
    }
}

fn uses_guava(context: &Context) -> bool {
    context
        .resolver
        .scope
        .single
        .values()
        .any(|name| name == "com.google.common.io.Files")
}

/// The declared type to turn into `Reader` or `Writer` when the new stream is stored in a variable of its own type.
fn variable_type_fix(
    context: &Context,
    creation: Node,
    class: &str,
    replacement: &str,
) -> Option<(usize, usize, String)> {
    let holder = parent(creation)?;
    let name = match holder.kind() {
        // `try (FileReader in = new FileReader(file))`: the resource declares its own type.
        "resource" => {
            let written = holder
                .child_by_field_name("type")
                .filter(|kind| context.text(*kind) != "var")?;
            let own = context
                .resolver
                .type_node(written)
                .is_some_and(|kind| kind.name() == class);
            return own.then(|| (written.start_byte(), written.end_byte(), replacement.to_string()));
        }
        "variable_declarator" => holder.child_by_field_name("name")?,
        "assignment_expression" if holder.child_by_field_name("right") == Some(creation) => {
            holder.child_by_field_name("left")?
        }
        _ => return None,
    };
    if holder.kind() == "assignment_expression"
        && !matches!(context.resolver.type_of(name), Some(Type::Class(own, _)) if own == class)
    {
        return None;
    }
    let text = context.text(name);
    let mut found = None;
    walk(context.file.tree.root_node(), |node| {
        if found.is_some()
            || node.kind() != "variable_declarator"
            || node
                .child_by_field_name("name")
                .is_none_or(|declared| context.text(declared) != text)
        {
            return;
        }
        let Some(declaration) = parent(node) else { return };
        let Some(written) = declaration.child_by_field_name("type") else {
            return;
        };
        if context.text(written) == "var"
            || context
                .resolver
                .type_node(written)
                .is_none_or(|kind| kind.name() != class)
        {
            return;
        }
        if holder.kind() == "assignment_expression" || holder.id() == node.id() {
            found = Some((written.start_byte(), written.end_byte(), replacement.to_string()));
        }
    });
    found
}

fn with_variable(fix: Fix, edit: Option<(usize, usize, String)>) -> Fix {
    match edit {
        Some((start, end, text)) => fix.and(start, end, text),
        None => fix,
    }
}

fn buffered_parent<'t>(context: &Context, creation: Node<'t>, class: &str) -> Node<'t> {
    let outer = parent(creation)
        .filter(|list| list.kind() == "argument_list")
        .and_then(parent);
    match outer {
        Some(outer)
            if constructor_of(
                context,
                outer,
                class,
                &[
                    &["java.io.Writer"],
                    &["java.io.Writer", "int"],
                    &["java.io.Reader"],
                    &["java.io.Reader", "int"],
                ],
            ) =>
        {
            outer
        }
        _ => creation,
    }
}

fn file_reader(context: &Context, node: Node) -> Vec<Fix> {
    let arg = arguments(node)[0];
    let target = buffered_parent(context, node, "java.io.BufferedReader");
    let edit = variable_type_fix(context, node, "java.io.FileReader", "Reader");
    CHARSETS
        .iter()
        .filter_map(|charset| {
            let fix = if uses_guava(context) {
                Fix::replace(
                    target.start_byte(),
                    target.end_byte(),
                    format!("Files.newReader({}, {charset})", to_file(context, arg)?),
                )
            } else {
                Fix::replace(
                    target.start_byte(),
                    target.end_byte(),
                    format!("Files.newBufferedReader({}, {charset})", to_path(context, arg)?),
                )
            };
            Some(with_variable(fix, edit.clone()).with_imports())
        })
        .collect()
}

fn file_writer(context: &Context, node: Node) -> Vec<Fix> {
    let args = arguments(node);
    let target = buffered_parent(context, node, "java.io.BufferedWriter");
    let edit = variable_type_fix(context, node, "java.io.FileWriter", "Writer");
    let guava = uses_guava(context);
    CHARSETS
        .iter()
        .filter_map(|charset| {
            let text = if args.len() == 1 && guava {
                format!("Files.newWriter({}, {charset})", to_file(context, args[0])?)
            } else {
                let head = if guava { "java.nio.file.Files" } else { "Files" };
                let mut text = format!("{head}.newBufferedWriter({}, {charset}", to_path(context, args[0])?);
                if let Some(append) = args.get(1) {
                    match append.kind() {
                        "true" => text.push_str(", CREATE, APPEND"),
                        "false" => {}
                        _ => {
                            let options = "new StandardOpenOption[]";
                            let given = context.text(*append);
                            let _ = write!(text, ", {given} ? {options} {{CREATE, APPEND}} : {options} {{CREATE}}");
                        }
                    }
                }
                text.push(')');
                text
            };
            Some(with_variable(Fix::replace(target.start_byte(), target.end_byte(), text), edit.clone()).with_imports())
        })
        .collect()
}

fn byte_string(tree: Node, outer: Node) -> Vec<Fix> {
    let Some(receiver) = tree.child_by_field_name("object") else {
        return Vec::new();
    };
    let build = |prefix: &str, suffix: &str| {
        let head = match outer.child_by_field_name("object") {
            Some(object) => Fix::replace(object.end_byte(), tree.start_byte(), format!(".{prefix}")),
            None => Fix::replace(outer.start_byte(), tree.start_byte(), prefix),
        };
        head.and(receiver.end_byte(), tree.end_byte(), suffix)
    };
    vec![
        build("copyFromUtf8(", ""),
        build("copyFrom(", ", Charset.defaultCharset()").with_imports(),
    ]
}

fn wrap_print(arg: Node, text: impl Fn(&str) -> (String, String)) -> Vec<Fix> {
    CHARSETS
        .iter()
        .map(|charset| {
            let (before, after) = text(charset);
            let fix = Fix::new()
                .insert(arg.start_byte(), before)
                .insert(arg.end_byte(), after);
            fix.with_imports()
        })
        .collect()
}

pub fn default_charset(context: &Context, node: Node) {
    let fixes = match node.tag() {
        "method_invocation" => call_fixes(context, node),
        "object_creation_expression" => creation_fixes(context, node),
        _ => return,
    };
    if let Some(fixes) = fixes {
        context.report_fixed("DefaultCharset", node, preferred(node), MESSAGE, &fixes);
    }
}

fn call_fixes(context: &Context, call: Node) -> Option<Vec<Fix>> {
    let name = call.child_by_field_name("name")?;
    let is_call = |signature: &str| context.resolver.matches_sig(call, signature);
    let uses_default = match context.text(name) {
        "getBytes" => {
            !is_ascii_constant_bytes(context, call)
                && call.child_by_field_name("object").is_some()
                && is_call("java.lang.String#getBytes()")
        }
        "newWriter" => is_call("com.google.common.io.Files#newWriter(java.lang.String)"),
        "toString" => arguments(call).is_empty() && is_call("java.io.ByteArrayOutputStream#toString()"),
        _ => false,
    };
    if !uses_default {
        return None;
    }
    let copied = parent(call)
        .filter(|list| context.text(name) == "getBytes" && list.kind() == "argument_list")
        .and_then(parent)
        .filter(|outer| outer.kind() == "method_invocation")
        .filter(|outer| {
            let resolver = context.resolver;
            resolver.matches_sig(*outer, "com.google.protobuf.ByteString#copyFrom(_*)")
        });
    Some(match copied {
        Some(outer) => byte_string(call, outer),
        None => append_charsets(call, name.end_byte()),
    })
}

fn creation_fixes(context: &Context, node: Node) -> Option<Vec<Fix>> {
    let creates = |class: &str, shapes: &[&[&str]]| constructor_of(context, node, class, shapes);
    let appended = || append_charsets(node, node.child_by_field_name("type").unwrap_or(node).end_byte());
    let file: [&[&str]; 2] = [&["java.io.File"], &["java.lang.String"]];
    if creates("java.lang.String", &[&["byte[]"], &["byte[]", "int", "int"]]) {
        let is_ascii = |bytes: &Node| is_ascii_constant_bytes(context, *bytes);
        return (!arguments(node).first().is_some_and(is_ascii)).then(appended);
    }
    if creates("java.io.OutputStreamWriter", &[&["java.io.OutputStream"]])
        || creates("java.io.InputStreamReader", &[&["java.io.InputStream"]])
    {
        return Some(appended());
    }
    if creates("java.io.FileReader", &file) {
        return Some(file_reader(context, node));
    }
    let appending: [&[&str]; 2] = [&["java.io.File", "boolean"], &["java.lang.String", "boolean"]];
    if creates("java.io.FileWriter", &file) || creates("java.io.FileWriter", &appending) {
        return Some(file_writer(context, node));
    }
    let scanned: [&[&str]; 4] = [
        &["java.io.InputStream"],
        &["java.io.File"],
        &["java.nio.file.Path"],
        &["java.nio.channels.ReadableByteChannel"],
    ];
    if creates("java.io.PrintWriter", &file) || creates("java.util.Scanner", &scanned) {
        let end = arguments(node)[0].end_byte();
        let with = |charset: &&str| Fix::new().insert(end, format!(", {charset}")).with_imports();
        return Some(CHARSETS.iter().map(with).collect());
    }
    let printed: [&[&str]; 2] = [&["java.io.OutputStream"], &["java.io.OutputStream", "boolean"]];
    creates("java.io.PrintWriter", &printed).then(|| {
        wrap_print(arguments(node)[0], |charset| {
            let before = "new BufferedWriter(new OutputStreamWriter(";
            (before.to_string(), format!(", {charset}))"))
        })
    })
}
