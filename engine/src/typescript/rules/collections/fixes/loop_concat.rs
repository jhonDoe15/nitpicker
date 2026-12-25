//! `loopConcatFix`: each `name = name.concat(value);` of the loop becomes a `push` of what `concat` would add.
use super::loop_plan::Write;
use super::proofs::{has_dense_definite_array_type, is_appended_as_one};
use super::reduce::{Facts, expression_text};
use crate::typescript::rules::signatures::is_function;
use crate::typescript::rules::support::fixes::Edit;
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;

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

fn is_plain_object(object: Node) -> bool {
    object
        .nodes("properties")
        .iter()
        .all(|property| property.is("Property") && !property.flag("computed"))
}

/// `getScope(node).block`: the innermost node holding a scope around it; a function's body is the function's.
fn scope_block(node: Node) -> Option<Node> {
    node.ancestors().find(|ancestor| {
        let function_body = ancestor.is("BlockStatement")
            && ancestor
                .parent()
                .is_some_and(|parent| parent.node("body") == Some(*ancestor) && is_function(parent));
        SCOPE_BLOCKS.contains(&ancestor.kind())
            && !function_body
            && (!LOOP_HEADS.contains(&ancestor.kind()) || declares_lexically(*ancestor))
    })
}

impl<'s> Facts<'_, '_, 's> {
    fn declared_below(&self, block: Node, name: &str) -> bool {
        block.subtree().any(|node| {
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

    /// `freeName`: `item`, or `item2` and on, that no scope at the statement or under it has.
    fn free_name(&self, statement: Node) -> Option<String> {
        let block = scope_block(statement)?;
        (0..MAX_SUFFIX)
            .map(|index| {
                if index == 0 {
                    "item".to_string()
                } else {
                    format!("item{}", index + 1)
                }
            })
            .find(|name| {
                let taken = self.scopes.variable_by_name(name, statement.start()).is_some()
                    || !self.scopes.through(name).is_empty();
                !taken && !self.declared_below(block, name)
            })
    }

    fn is_single_value(&self, argument: Node) -> bool {
        if argument.is("ObjectExpression") {
            return is_plain_object(argument);
        }
        argument.is("Literal") || is_appended_as_one(self.types, argument)
    }

    fn concat_statement(&self, write: &Write<'s>, name: &str) -> Option<String> {
        let argument = *write.tail.first()?;
        if argument.is("ArrayExpression") {
            let elements = argument.list("elements");
            let items: Vec<Node> = elements
                .iter()
                .flatten()
                .filter(|element| !element.is("SpreadElement"))
                .copied()
                .collect();
            if items.len() != elements.len() || items.is_empty() {
                return None;
            }
            let texts: Vec<String> = items.iter().map(|item| expression_text(self.context, *item)).collect();
            return Some(format!("{name}.push({});", texts.join(", ")));
        }
        if self.is_single_value(argument) {
            return Some(format!("{name}.push({});", expression_text(self.context, argument)));
        }
        let item = self.free_name(write.statement)?;
        has_dense_definite_array_type(self.types, argument).then(|| {
            format!(
                "for (const {item} of {}) {name}.push({item});",
                expression_text(self.context, argument)
            )
        })
    }

    /// The `pushOntoArray` suggestion's edits for the accumulator `symbol`.
    pub fn loop_concat_fix(&self, symbol: SymbolId) -> Option<Vec<Edit>> {
        self.loop_plan(symbol, |write, name| self.concat_statement(write, name))
    }
}
