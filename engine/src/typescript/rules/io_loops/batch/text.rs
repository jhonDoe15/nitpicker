//! The text the batch suggestions write: free names for the hoisted block, its indent, a call with parts of it
//! replaced, and plural names.
use super::Ask;
use crate::typescript::rules::signatures::is_function;
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::sync::LazyLock;

pub const CHUNK: u32 = 500;
const MAX_SUFFIX: usize = 50;
const SCOPE_BLOCKS: [&str; 13] = [
    "FunctionDeclaration",
    "FunctionExpression",
    "ArrowFunctionExpression",
    "ClassDeclaration",
    "ClassExpression",
    "BlockStatement",
    "ForStatement",
    "ForInStatement",
    "ForOfStatement",
    "CatchClause",
    "SwitchStatement",
    "StaticBlock",
    "Program",
];
const LOOP_HEADS: [&str; 3] = ["ForStatement", "ForInStatement", "ForOfStatement"];
static TYPESCRIPT_FILE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\.[cm]?tsx?$").expect("pattern"));

pub fn is_typescript_file(path: &str) -> bool {
    TYPESCRIPT_FILE.is_match(path)
}

/// `indentOf`: the spaces and tabs that start the node's line, up to the node.
pub fn indent_of(text: &str, node: Node) -> String {
    let start = node.start() as usize;
    let line_start = text[..start].rfind('\n').map_or(0, |at| at + 1);
    text[line_start..start]
        .chars()
        .take_while(|character| *character == ' ' || *character == '\t')
        .collect()
}

/// `spliced`: the text of `outer` with each edit's range replaced.
pub fn spliced(text: &str, outer: (u32, u32), edits: &[((u32, u32), String)]) -> String {
    let mut sorted: Vec<&((u32, u32), String)> = edits.iter().collect();
    sorted.sort_by_key(|((start, _), _)| *start);
    let mut found = String::new();
    let mut position = outer.0 as usize;
    for ((start, end), replacement) in sorted {
        found.push_str(&text[position..*start as usize]);
        found.push_str(replacement);
        position = *end as usize;
    }
    found.push_str(&text[position..outer.1 as usize]);
    found
}

/// `pluralOf`.
pub fn plural_of(name: &str) -> String {
    let characters: Vec<char> = name.chars().collect();
    let last = characters.last().copied();
    let before = characters.len().checked_sub(2).map(|at| characters[at]);
    if last == Some('s') && before.is_some_and(|before| before != 's') {
        return name.to_string();
    }
    if last == Some('y') && before.is_some_and(|before| !"aeiou".contains(before)) {
        return format!("{}ies", &name[..name.len() - 1]);
    }
    let sibilant = ["s", "x", "ch", "sh"].iter().any(|ending| name.ends_with(ending));
    if sibilant {
        format!("{name}es")
    } else {
        format!("{name}s")
    }
}

/// A `for` loop has a scope of its own only when its head declares with `let`, `const` or `using`.
fn declares_lexically(looped: Node) -> bool {
    let head = looped.node(if looped.is("ForStatement") { "init" } else { "left" });
    head.is_some_and(|head| head.is("VariableDeclaration") && head.text("kind").is_some_and(|kind| kind != "var"))
}

fn is_mapped_key(node: Node) -> bool {
    node.parent().is_some_and(|parent| {
        parent.is("TSMappedType")
            || (parent.is("TSTypeParameter") && parent.parent().is_some_and(|holder| holder.is("TSMappedType")))
    })
}

/// `getScope(node).block`: the node itself or the innermost node around it that holds a scope.
fn scope_block(node: Node) -> Option<Node> {
    std::iter::once(node).chain(node.ancestors()).find(|candidate| {
        let function_body = candidate.is("BlockStatement")
            && candidate
                .parent()
                .is_some_and(|parent| parent.node("body") == Some(*candidate) && is_function(parent));
        SCOPE_BLOCKS.contains(&candidate.kind())
            && !function_body
            && (!LOOP_HEADS.contains(&candidate.kind()) || declares_lexically(*candidate))
    })
}

impl Ask<'_, '_, '_> {
    fn declared_below(&self, block: Node, name: &str) -> bool {
        std::iter::once(block).chain(block.subtree()).any(|node| {
            node.is("Identifier")
                && node.name().is_some_and(|found| found == name)
                && (is_mapped_key(node)
                    || self.scopes.variable_named(node).is_some_and(|symbol| {
                        self.scopes
                            .defs(symbol)
                            .iter()
                            .any(|definition| definition.name == node)
                    }))
        })
    }

    fn is_taken(&self, sites: &[Node], name: &str) -> bool {
        sites.iter().any(|site| self.scopes.find_by_name(name, *site).is_some())
            || !self.scopes.through(name).is_empty()
    }

    /// `freeName`: `base`, or `base2` and on, that no scope at the sites sees and no scope at or under `within`
    /// declares.
    pub fn free_name(&self, sites: &[Node], within: Node, base: &str) -> Option<String> {
        let block = scope_block(within)?;
        (0..MAX_SUFFIX)
            .map(|index| {
                if index == 0 {
                    base.to_string()
                } else {
                    format!("{base}{}", index + 1)
                }
            })
            .find(|name| !(self.is_taken(sites, name) || self.declared_below(block, name)))
    }

    /// `freeName` of each base, at and within the statement the block goes before.
    pub fn free_names<const N: usize>(&self, at: Node, bases: [&str; N]) -> Option<[String; N]> {
        let names: Option<Vec<String>> = bases.iter().map(|base| self.free_name(&[at], at, base)).collect();
        names?.try_into().ok()
    }
}
