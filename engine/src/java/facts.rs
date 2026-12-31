//! Per-file facts for project passes: a token stream for duplicate detection and per-method metrics.
use crate::engine::nodes::sitter::token_kind;
use crate::engine::source::{SourceFile, Token, children};
use crate::engine::{FileFacts, FunctionMetric};
use crate::java::fields::Fields;
use tree_sitter::Node;

const DECISIONS: &[&str] = &[
    "if_statement",
    "for_statement",
    "enhanced_for_statement",
    "while_statement",
    "do_statement",
    "catch_clause",
    "ternary_expression",
    "switch_label",
    "switch_rule",
];
const NESTING: &[&str] = &[
    "if_statement",
    "for_statement",
    "enhanced_for_statement",
    "while_statement",
    "do_statement",
    "try_statement",
    "switch_expression",
    "lambda_expression",
];

fn decides(node: Node) -> bool {
    let logical = || {
        node.field("operator")
            .is_some_and(|op| matches!(op.kind(), "&&" | "||"))
    };
    DECISIONS.contains(&node.kind()) || (node.kind() == "binary_expression" && logical())
}

/// The number of paths through a method and its deepest nesting.
fn paths_and_nesting(method: Node) -> (u32, u32) {
    let (mut cyclomatic, mut max_nesting) = (1, 0);
    let mut pending = vec![(method, 0)];
    while let Some((node, outer)) = pending.pop() {
        cyclomatic += u32::from(decides(node));
        let depth = outer + u32::from(NESTING.contains(&node.kind()));
        max_nesting = max_nesting.max(depth);
        pending.extend(children(node).into_iter().map(|child| (child, depth)));
    }
    (cyclomatic, max_nesting)
}

fn metric(file: &SourceFile, method: Node) -> FunctionMetric {
    let (cyclomatic, max_nesting) = paths_and_nesting(method);
    FunctionMetric {
        file: file.path.clone(),
        name: method.field("name").map_or_default(|n| file.text_of(n).to_string()),
        line: file.line(method),
        lines: method.end_position().row - method.start_position().row + 1,
        cyclomatic,
        parameters: method.field("parameters").map_or(0, |p| p.named_child_count() as u32),
        max_nesting,
    }
}

pub fn facts(file: &SourceFile) -> FileFacts {
    let mut facts = FileFacts::default();
    let mut cursor = file.tree.root_node().walk();
    loop {
        let node = cursor.node();
        let kind = node.kind();
        if matches!(kind, "method_declaration" | "constructor_declaration") {
            facts.functions.push(metric(file, node));
        }
        let skip_imports = matches!(
            kind,
            "import_declaration"
                | "module_import_declaration"
                | "package_declaration"
                | "line_comment"
                | "block_comment"
        );
        let leaf = node.child_count() == 0;
        if leaf && !skip_imports {
            facts.tokens.push(Token {
                kind: token_kind(file, node),
                line: node.start_position().row as u32 + 1,
            });
        }
        if !skip_imports && cursor.goto_first_child() {
            continue;
        }
        loop {
            if cursor.goto_next_sibling() {
                break;
            }
            if !cursor.goto_parent() {
                return facts;
            }
        }
    }
}
