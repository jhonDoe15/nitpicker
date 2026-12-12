//! `tree --plugin-view <file>`: the file's tree as a plugin reads it, printed only through the host interface's own
//! answers, so the printout and what a plugin sees cannot drift. One node per line, indented by depth: the field of
//! its parent it sits in, its kind, its handle, its span (line:column-line:column, columns in UTF-16 units from 1),
//! its fields that hold nodes, every attribute the host answers, and the text of a node with no child nodes.
use crate::custom::plugin::host::{Lines, Offered, Tree};

fn line_of(tree: &dyn Tree, lines: &Lines, node: u32, depth: usize) -> Option<(String, Vec<u32>)> {
    let offered = Offered { tree, lines, captures: &[] };
    let field = tree.field_of(node)?.map(|field| format!("{field}: ")).unwrap_or_default();
    let span = offered.span(node)?;
    let mut line = format!("{}{field}{} #{node} {}:{}-{}:{}", "  ".repeat(depth), tree.kind(node)?, span.line, span.column, span.end_line, span.end_column);
    let fields = tree.fields(node)?;
    if !fields.is_empty() {
        line.push_str(&format!(" fields=[{}]", fields.join(",")));
    }
    for key in tree.attribute_keys(node)? {
        if let Some(value) = tree.attribute(node, &key)? {
            line.push_str(&format!(" {key}={value:?}"));
        }
    }
    let children = tree.children(node)?;
    if children.is_empty() {
        line.push_str(&format!(" {}", crate::custom::printer::quoted(offered.text(node)?)));
    }
    Some((line, children))
}

fn print(tree: &dyn Tree, roots: Vec<u32>) -> String {
    let lines = Lines::of(tree.source());
    let mut out = String::new();
    let mut stack: Vec<(u32, usize)> = roots.into_iter().rev().map(|root| (root, 0)).collect();
    while let Some((node, depth)) = stack.pop() {
        let Some((line, children)) = line_of(tree, &lines, node, depth) else { continue };
        out.push_str(&line);
        out.push('\n');
        stack.extend(children.into_iter().rev().map(|child| (child, depth + 1)));
    }
    out
}

/// The plugin view of a file: the ESTree view for TypeScript and JavaScript, the PMD-shaped tree for Java.
pub fn plugin_view(path: &str, text: &str, java: bool) -> Result<String, String> {
    use crate::java::pmd::tree::ROOT;
    if !java {
        return Ok(crate::custom::plugin::run::with_estree(path, text, |tree, view| print(tree, vec![view.program().index])));
    }
    let printed = crate::custom::plugin::run::with_pmd(path, text, |tree, built| {
        let roots = built.nodes.iter().enumerate().filter(|(_, node)| node.parent == ROOT).map(|(id, _)| id as u32).collect();
        print(tree, roots)
    });
    printed.ok_or_else(|| "the Java grammar cannot read the file".to_string())
}
