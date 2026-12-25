//! `tree --plugin-view <file>`: the file's tree as a plugin reads it, printed only through the host interface's own
//! answers, so the printout and what a plugin sees cannot drift. One node per line, indented by depth: the field of
//! its parent it sits in, its kind, its handle, its span (line:column-line:column, columns in UTF-16 units from 1),
//! its fields that hold nodes, every attribute the host answers, and the text of a node with no child nodes.
use crate::custom::plugin::host::{Lines, Offered, Tree};

fn line_of(tree: &dyn Tree, lines: &Lines, node: u32, depth: usize) -> Option<(String, Vec<u32>)> {
    let offered = Offered {
        tree,
        lines,
        captures: &[],
    };
    let field = tree
        .field_of(node)?
        .map(|field| format!("{field}: "))
        .unwrap_or_default();
    let span = offered.span(node)?;
    let mut line = format!(
        "{}{field}{} #{node} {}:{}-{}:{}",
        "  ".repeat(depth),
        tree.kind(node)?,
        span.line,
        span.column,
        span.end_line,
        span.end_column
    );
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
        let Some((line, children)) = line_of(tree, &lines, node, depth) else {
            continue;
        };
        out.push_str(&line);
        out.push('\n');
        stack.extend(children.into_iter().rev().map(|child| (child, depth + 1)));
    }
    out
}

/// Builds the ESTree view of a TypeScript or JavaScript file as plugins see it, and hands it over with the view.
fn with_estree<R>(
    path: &str,
    text: &str,
    then: impl FnOnce(&crate::custom::plugin::typescript::Estree, &crate::typescript::rules::support::view::View) -> R,
) -> R {
    use crate::typescript::rules::support::{scope::Scopes, view::View};
    crate::typescript::with_parsed(path, text, |file| {
        let built = oxc_semantic::SemanticBuilder::new()
            .with_build_nodes(true)
            .build(file.program);
        let view = View::of(file.program, file.halves);
        let scopes = Scopes::of(&built.semantic, &view);
        let typed =
            !path.ends_with(".js") && !path.ends_with(".jsx") && !path.ends_with(".mjs") && !path.ends_with(".cjs");
        then(
            &crate::custom::plugin::typescript::Estree {
                view: &view,
                scopes: &scopes,
                text,
                path,
                typed,
            },
            &view,
        )
    })
}

/// Builds the PMD-shaped tree of a Java file as plugins see it, without the project's types, and hands it over
/// with the tree; none when the grammar cannot read the file.
fn with_pmd<R>(
    path: &str,
    text: &str,
    then: impl FnOnce(&crate::custom::plugin::java::Pmd, &crate::java::pmd::tree::PmdTree) -> R,
) -> Option<R> {
    use crate::java::pmd::tree::PmdTree;
    let tree = crate::engine::runner::parse_text(text, &crate::java::Java)?;
    let names = crate::java::grammar::names::escaped(text, &tree);
    let file = crate::engine::source::SourceFile {
        path: path.into(),
        text: text.to_string(),
        tree,
        names,
        lone_returns: Vec::new(),
        above: Default::default(),
        patterns: Default::default(),
    };
    let index = crate::java::types::index::TypeIndex::default();
    let scope = crate::java::types::scope::FileScope::of(&file);
    let resolver = crate::java::types::scope::Resolver::new(&index, &file, &scope);
    let built = PmdTree::build(&file, file.tree.root_node(), &resolver);
    let machine = crate::java::pmd::xpath::eval::Machine::new(&built, &file, &resolver);
    Some(then(&crate::custom::plugin::java::Pmd { machine: &machine }, &built))
}

/// The plugin view of a file: the ESTree view for TypeScript and JavaScript, the PMD-shaped tree for Java.
pub fn plugin_view(path: &str, text: &str, java: bool) -> Result<String, String> {
    use crate::java::pmd::tree::ROOT;
    if !java {
        return Ok(with_estree(path, text, |tree, view| {
            print(tree, vec![view.program().index])
        }));
    }
    let printed = with_pmd(path, text, |tree, built| {
        let roots = built
            .nodes
            .iter()
            .enumerate()
            .filter(|(_, node)| node.parent == ROOT)
            .map(|(id, _)| id as u32)
            .collect();
        print(tree, roots)
    });
    printed.ok_or_else(|| "the Java grammar cannot read the file".to_string())
}
