//! `analysis/imported/declared-arrays.mts`: whether an expression is a list by the types, constants and functions it
//! names, in this file or in the ones it imports from.
use super::{Declared, Module, constant_value, declaration_of, module_name};
use crate::typescript::resolve::{note_unread, take_unread};
use crate::typescript::rules::security_values::{defs, is_function_node};
use crate::typescript::rules::support::nodes::unparenthesized_type;
use crate::typescript::rules::support::scope::DefKind;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::test_checks::builds_array;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

const MAX_CANDIDATES: usize = 200;

/// What is asked of a name.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Role {
    Type,
    Value,
    Called,
}

/// The folder a name is imported into, the module and the exported name, what it is asked for, and if it is awaited.
type Question = (PathBuf, String, String, Role, bool);

/// `None` for anything that may not be a list, else whether a list was found; a cycle alone finds none.
type Shape = Option<bool>;

static ANSWERS: LazyLock<Mutex<HashMap<Question, (Shape, Option<String>)>>> = LazyLock::new(Default::default);

#[derive(Default)]
struct Search {
    seen: HashSet<(PathBuf, u32)>,
}

fn question(module: Module, identifier: Node, role: Role, awaited: bool) -> Option<Question> {
    let found = defs(module.scopes, identifier);
    let [definition] = found.as_slice() else { return None };
    let source = definition.node.parent().filter(|_| definition.kind == DefKind::ImportBinding && !module.imported)?;
    let folder = module.path.parent().map(Path::to_path_buf)?;
    Some((folder, module_name(source.node("source"))?, module_name(definition.node.node("imported"))?, role, awaited))
}

fn splits_text(node: Node) -> bool {
    node.is("MemberExpression") && node.node("property").is_some_and(|name| name.is("Identifier") && name.name().as_deref() == Some("split"))
}

/// The nodes of a function's body that are in no function nested in it.
fn own_nodes(body: Node) -> Vec<Node> {
    let mut nodes = vec![body];
    let mut index = 0;
    while index < nodes.len() {
        if index == 0 || !is_function_node(nodes[index]) {
            nodes.extend(nodes[index].children());
        }
        index += 1;
    }
    nodes
}

impl Search {
    fn all(&mut self, module: Module, nodes: &[Node], awaited: bool) -> Shape {
        let mut found = if nodes.is_empty() { None } else { Some(false) };
        for node in nodes {
            found = Some(found? | self.shape(module, *node, awaited)?);
        }
        found
    }

    fn reference(&mut self, module: Module, node: Node, awaited: bool) -> Shape {
        let name = node.node("typeName").filter(|name| name.is("Identifier"))?;
        let text = name.name().unwrap_or_default();
        let argument = node.node("typeArguments").and_then(|arguments| arguments.nodes("params").into_iter().next());
        if let Some(argument) = argument.filter(|_| text == "Readonly" || (text == "Promise" && awaited)) {
            return self.shape(module, argument, awaited);
        }
        if matches!(text.as_ref(), "Array" | "ReadonlyArray") {
            return Some(true);
        }
        self.named(module, name, Role::Type, awaited)
    }

    fn returned(&mut self, module: Module, called: Node, awaited: bool) -> Shape {
        let body = called.node("body")?;
        if called.flag("generator") || std::iter::once(body).chain(body.subtree()).any(splits_text) {
            return None;
        }
        if let Some(stated) = called.node("returnType").and_then(|stated| stated.node("typeAnnotation")) {
            return self.shape(module, stated, awaited);
        }
        if called.flag("async") && !awaited {
            return None;
        }
        if !body.is("BlockStatement") {
            return self.shape(module, body, awaited);
        }
        let returns = own_nodes(body).into_iter().filter(|node| node.is("ReturnStatement"));
        let values: Option<Vec<Node>> = returns.map(|statement| statement.node("argument")).collect();
        self.all(module, &values?, awaited)
    }

    fn declared(&mut self, declared: Declared, role: Role, awaited: bool) -> Shape {
        let Declared::Here(module, definition) = declared else { return None };
        match role {
            Role::Type => {
                let alias = Some(definition.node).filter(|node| node.is("TSTypeAliasDeclaration"))?;
                self.shape(module, alias.node("typeAnnotation")?, awaited)
            }
            Role::Value => {
                let stated = definition.name.node("typeAnnotation").and_then(|stated| stated.node("typeAnnotation"));
                self.shape(module, stated.or_else(|| constant_value(definition))?, awaited)
            }
            Role::Called => {
                let function = definition.kind == DefKind::FunctionName;
                let called = if function { Some(definition.node) } else { constant_value(definition) };
                self.returned(module, called.filter(|called| is_function_node(*called))?, awaited)
            }
        }
    }

    fn asked(&mut self, module: Module, identifier: Node, role: Role, awaited: bool) -> Shape {
        let mut shape = None;
        declaration_of(module, identifier, &mut |declared| shape = self.declared(declared, role, awaited));
        shape
    }

    /// What the name is, from the answers of this run when the linted file imports it: tests of a folder ask for the
    /// same helpers over and over.
    fn named(&mut self, module: Module, identifier: Node, role: Role, awaited: bool) -> Shape {
        let Some(question) = question(module, identifier, role, awaited) else {
            return self.asked(module, identifier, role, awaited);
        };
        let known = ANSWERS.lock().expect("lock").get(&question).cloned();
        let (shape, unread) = known.unwrap_or_else(|| {
            let earlier = take_unread();
            let shape = Search::default().asked(module, identifier, role, awaited);
            let answer = (shape, take_unread());
            if let Some(file) = earlier {
                note_unread(Path::new(&file));
            }
            ANSWERS.lock().expect("lock").insert(question, answer.clone());
            answer
        });
        if let Some(file) = unread {
            note_unread(Path::new(&file));
        }
        shape
    }

    fn shape(&mut self, module: Module, node: Node, awaited: bool) -> Shape {
        let node = unparenthesized_type(node);
        if !self.seen.insert((module.path.to_path_buf(), node.index)) {
            return Some(false);
        }
        if self.seen.len() > MAX_CANDIDATES {
            return None;
        }
        match node.kind() {
            "TSArrayType" | "TSTupleType" | "ArrayExpression" => Some(true),
            "TSTypeOperator" => {
                let inner = node.node("typeAnnotation").filter(|_| node.text("operator").as_deref() == Some("readonly"));
                self.shape(module, inner?, awaited)
            }
            "TSUnionType" => {
                let stated = node.nodes("types").into_iter().filter(|member| !matches!(member.kind(), "TSUndefinedKeyword" | "TSNullKeyword"));
                self.all(module, &stated.collect::<Vec<_>>(), awaited)
            }
            "TSTypeReference" => self.reference(module, node, awaited),
            "Identifier" => self.named(module, node, Role::Value, awaited),
            "CallExpression" if builds_array(module.scopes, node) => Some(true),
            "CallExpression" => self.named(module, node.node("callee").filter(|callee| callee.is("Identifier"))?, Role::Called, awaited),
            "AwaitExpression" => self.shape(module, node.node("argument")?, true),
            "ConditionalExpression" => self.all(module, &[node.node("consequent")?, node.node("alternate")?], awaited),
            "ChainExpression" | "TSAsExpression" | "TSNonNullExpression" | "TSSatisfiesExpression" | "TSTypeAssertion" => {
                self.shape(module, node.node("expression")?, awaited)
            }
            _ => None,
        }
    }
}

pub fn is_declared_array(module: Module, node: Option<Node>) -> bool {
    node.and_then(|node| Search::default().shape(module, node, false)) == Some(true)
}
