//! `no-parse-held-across-project-read`: a whole-project list of per-file parses kept alive during a second
//! whole-project read. Ported from `no-parse-held-across-project-read.mts`.
use crate::typescript::rules::Context;
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::runtime::catch_names::{declared_symbol, variable_references};
use crate::typescript::rules::runtime::walk::name_of;
use crate::typescript::rules::support::nodes::is_function;
use crate::typescript::rules::support::scope::Reference;
use crate::typescript::rules::support::view::Node;

const RULE: &str = "no-parse-held-across-project-read";
const MESSAGE: &str = "This per-file parse is still reachable while the same file list is read or parsed again below, and the second read does not use it, so the two peaks add up. Move the parse and the facts taken from it into their own function and run the second read after it returns.";
const READ_PREFIXES: [&str; 6] = ["parse", "read", "load", "scan", "exec", "spawn"];
const MAPPERS: [&str; 2] = ["map", "flatMap"];

fn is_read_name(name: &str) -> bool {
    READ_PREFIXES.iter().any(|prefix| {
        name.strip_prefix(prefix).is_some_and(|rest| {
            let mut characters = rest.chars();
            characters.next().is_none_or(|first| {
                first.is_ascii_uppercase() && characters.all(|c| c.is_ascii_alphanumeric() || c == '_')
            })
        })
    })
}

fn callee_name(call: Node) -> Option<String> {
    let callee = call.node("callee")?;
    if callee.is("MemberExpression") && !callee.flag("computed") {
        name_of(callee.node("property"))
    } else {
        name_of(Some(callee))
    }
}

fn read_calls(root: Node) -> Vec<Node> {
    root.descendants()
        .into_iter()
        .filter(|node| node.is("CallExpression") && callee_name(*node).is_some_and(|name| is_read_name(&name)))
        .collect()
}

/// The identifier a declarator's map call goes over, when its callback reads each item.
fn per_file_source(declarator: Node) -> Option<Node> {
    declarator.node("id").filter(|id| id.is("Identifier"))?;
    let init = declarator.node("init").filter(|init| init.is("CallExpression"))?;
    let callee = init.node("callee").filter(|callee| callee.is("MemberExpression"))?;
    if !name_of(callee.node("property")).is_some_and(|name| MAPPERS.contains(&name.as_str())) {
        return None;
    }
    let mapper = init.list("arguments").first().copied().flatten()?;
    let object = callee.node("object").filter(|object| object.is("Identifier"))?;
    (is_function(mapper) && !read_calls(mapper.node("body")?).is_empty()).then_some(object)
}

fn same_source_read(source: Node, statement: Node) -> bool {
    let name = source.name();
    read_calls(statement).into_iter().any(|call| {
        call.list("arguments")
            .into_iter()
            .flatten()
            .any(|argument| argument.name().is_some() && argument.name() == name)
    })
}

fn used_after(references: &[Reference], declarator: Node, statement: Node) -> bool {
    references.iter().any(|reference| {
        Some(reference.identifier) != declarator.node("id") && reference.identifier.end() > statement.start()
    })
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let env = Env {
        scopes,
        source: context.file.text,
    };
    let mut found = Vec::new();
    for node in view.nodes().filter(|node| node.is("VariableDeclarator")) {
        let Some(source) = per_file_source(node) else { continue };
        let Some(block) = node
            .parent()
            .and_then(|declaration| declaration.parent())
            .filter(|block| block.is("BlockStatement"))
        else {
            continue;
        };
        if !block.ancestors().any(is_function) {
            continue;
        }
        let references = node
            .node("id")
            .and_then(|id| declared_symbol(scopes, id).map(|symbol| variable_references(env, id, symbol)))
            .unwrap_or_default();
        let held = block
            .nodes("body")
            .into_iter()
            .filter(|statement| statement.start() > node.end())
            .any(|statement| same_source_read(source, statement) && !used_after(&references, node, statement));
        if held {
            found.push(node);
        }
    }
    for node in found {
        context.report_range(RULE, node.start(), Some(node.end()), MESSAGE.to_string());
    }
}
