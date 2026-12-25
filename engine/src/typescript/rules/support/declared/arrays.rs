//! `analysis/imported/declared-arrays.mts`: whether an expression is a list by the types, constants and functions it
//! names, in this file or in the ones it imports from.
use super::members::{Step, is_const_assertion, key_of, member_step, property_value};
use super::types::{pattern_route, pushed};
use super::{Answers, Declared, Import, Module, annotation_of, declaration_of, namespace_import, wanted_import};
use crate::typescript::rules::security_values::is_function_node;
use crate::typescript::rules::signatures::name_of;
use crate::typescript::rules::support::nodes::unparenthesized_type;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::test_checks::builds_array;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::LazyLock;

const MAX_CANDIDATES: usize = 200;
/// Types whose members have the types of the members of their first argument.
const SAME_MEMBERS: [&str; 6] = ["NonNullable", "Omit", "Partial", "Pick", "Readonly", "Required"];

/// What is asked of a name.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Role {
    Type,
    Value,
    Called,
}

/// The way from a value to the list: whether the value is awaited, then the members that are read from it.
#[derive(Clone, Default, PartialEq, Eq, Hash)]
struct Way {
    awaited: bool,
    steps: Vec<Step>,
}

impl Way {
    fn through(&self, step: Step) -> Way {
        Way { awaited: self.awaited, steps: pushed(step, self.steps.clone()) }
    }

    fn along(&self, steps: Vec<Step>) -> Way {
        Way { awaited: self.awaited, steps }
    }

    /// The way that is left after an item of a list.
    fn past_item(&self) -> Option<Way> {
        let (first, rest) = self.steps.split_first()?;
        (*first == Step::Element).then(|| self.along(rest.to_vec()))
    }
}

/// The folder a name is imported into, the import, what it is asked for and the way on from there.
type Question = (PathBuf, Import, Role, Way);

/// `None` for anything that may not be a list, else whether a list was found; a cycle alone finds none.
type Shape = Option<bool>;

static ANSWERS: LazyLock<Answers<Question, Shape>> = LazyLock::new(Answers::default);

#[derive(Default)]
struct Search {
    seen: HashSet<(PathBuf, u32, Way)>,
}

fn question(module: Module, identifier: Node, role: Role, way: &Way) -> Option<Question> {
    let folder = module.path.parent().filter(|_| !module.imported)?;
    Some((folder.to_path_buf(), wanted_import(module, identifier)?, role, way.clone()))
}

fn splits_text(node: Node) -> bool {
    node.is("MemberExpression") && node.node("property").is_some_and(|name| name.is("Identifier") && name.name().as_deref() == Some("split"))
}

/// Whether the body splits a text for the list: for a member, where the member or a name like it is set.
fn makes_lines(body: Node, step: Option<&Step>) -> bool {
    let mut nodes = std::iter::once(body).chain(body.subtree());
    let Some(Step::Member(name)) = step else { return nodes.any(splits_text) };
    nodes.any(|node| {
        let value = match node.kind() {
            "Property" => node.node("value").filter(|_| key_of(node).as_deref() == Some(name)),
            "VariableDeclarator" => node.node("init").filter(|_| name_of(node.node("id")).as_deref() == Some(name)),
            _ => None,
        };
        value.is_some_and(|value| std::iter::once(value).chain(value.subtree()).any(splits_text))
    })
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
    fn all(&mut self, module: Module, nodes: &[Node], way: &Way) -> Shape {
        let mut found = if nodes.is_empty() { None } else { Some(false) };
        for node in nodes {
            found = Some(found? | self.shape(module, *node, way)?);
        }
        found
    }

    /// The type of the items of a list, or the list itself at the end of the way.
    fn list(&mut self, module: Module, items: &[Node], way: &Way) -> Shape {
        if way.steps.is_empty() { Some(true) } else { self.all(module, items, &way.past_item()?) }
    }

    fn reference(&mut self, module: Module, node: Node, way: &Way) -> Shape {
        let name = node.node("typeName")?;
        let text = name_of(Some(name)).unwrap_or_default();
        let arguments = node.node("typeArguments").map(|arguments| arguments.nodes("params")).unwrap_or_default();
        match (text.as_str(), arguments.as_slice()) {
            ("Promise", [argument]) if way.awaited => self.shape(module, *argument, way),
            ("Array" | "ReadonlyArray", _) => self.list(module, &arguments, way),
            ("Record", [_, value]) => self.shape(module, *value, &way.along(way.steps.split_first()?.1.to_vec())),
            (text, [argument, ..]) if SAME_MEMBERS.contains(&text) => self.shape(module, *argument, way),
            _ => self.named(module, name, Role::Type, way),
        }
    }

    fn returned(&mut self, module: Module, called: Node, way: &Way) -> Shape {
        let body = called.node("body")?;
        if called.flag("generator") || makes_lines(body, way.steps.first()) {
            return None;
        }
        if let Some(stated) = called.node("returnType").and_then(|stated| stated.node("typeAnnotation")) {
            return self.shape(module, stated, way);
        }
        if called.flag("async") && !way.awaited {
            return None;
        }
        if !body.is("BlockStatement") {
            return self.shape(module, body, way);
        }
        let returns = own_nodes(body).into_iter().filter(|node| node.is("ReturnStatement"));
        let values: Option<Vec<Node>> = returns.map(|statement| statement.node("argument")).collect();
        self.all(module, &values?, way)
    }

    fn declared(&mut self, declared: Declared, role: Role, way: &Way) -> Shape {
        let (Declared::Here(module, _) | Declared::Default(module, _)) = declared else { return None };
        match (role, declared) {
            (Role::Called, declared) => self.returned(module, declared.function()?, way),
            (Role::Value, Declared::Here(_, definition)) => {
                let (node, steps) = pattern_route(definition.name, way.steps.clone())?;
                self.shape(module, node, &way.along(steps))
            }
            (Role::Value, declared) => self.shape(module, declared.value()?, way),
            (Role::Type, Declared::Here(_, definition)) => match definition.node.kind() {
                "TSTypeAliasDeclaration" => self.shape(module, definition.node.node("typeAnnotation")?, way),
                "TSInterfaceDeclaration" => self.shape(module, definition.node, way),
                _ => None,
            },
            _ => None,
        }
    }

    fn asked(&mut self, module: Module, identifier: Node, role: Role, way: &Way) -> Shape {
        let mut shape = None;
        declaration_of(module, identifier, &mut |declared| shape = self.declared(declared, role, way));
        shape
    }

    /// What the name is, from the answers of this run when the linted file imports it: tests of a folder ask for the
    /// same helpers over and over.
    fn named(&mut self, module: Module, identifier: Node, role: Role, way: &Way) -> Shape {
        let Some(question) = question(module, identifier, role, way) else {
            return self.asked(module, identifier, role, way);
        };
        ANSWERS.answer(question, || Search::default().asked(module, identifier, role, way))
    }

    /// The member an object type states itself, else the one it has from a type it extends or is joined with.
    fn object_type(&mut self, module: Module, node: Node, way: &Way) -> Shape {
        let (Step::Member(name), rest) = way.steps.split_first()? else { return None };
        let stated = match node.kind() {
            "TSTypeLiteral" => node.nodes("members"),
            "TSInterfaceDeclaration" => node.node("body")?.nodes("body"),
            _ => Vec::new(),
        };
        let named = stated.iter().find(|member| key_of(**member).as_deref() == Some(name));
        if let Some(member) = named.or_else(|| stated.iter().find(|member| member.is("TSIndexSignature"))) {
            let stated = annotation_of(*member).filter(|_| !member.is("TSMethodSignature"))?;
            return self.shape(module, stated, &way.along(rest.to_vec()));
        }
        let joined = node.nodes("types").into_iter().find_map(|part| self.shape(module, part, way));
        let extended = node.nodes("extends").into_iter().filter_map(|part| part.node("expression"));
        joined.or_else(|| extended.into_iter().find_map(|part| self.named(module, part, Role::Type, way)))
    }

    /// What a type assertion says, or the value under it when the type says nothing.
    fn asserted(&mut self, module: Module, node: Node, way: &Way) -> Shape {
        let stated = node.node("typeAnnotation").filter(|_| !is_const_assertion(node));
        let shape = stated.and_then(|stated| self.shape(module, stated, way));
        shape.or_else(|| self.shape(module, node.node("expression")?, way))
    }

    fn shape(&mut self, module: Module, node: Node, way: &Way) -> Shape {
        let node = unparenthesized_type(node);
        if !self.seen.insert((module.path.to_path_buf(), node.index, way.clone())) {
            return Some(false);
        }
        if self.seen.len() > MAX_CANDIDATES {
            return None;
        }
        match node.kind() {
            "TSArrayType" => self.list(module, &[node.node("elementType")?], way),
            "TSTupleType" => self.list(module, &[], way),
            "ArrayExpression" => self.list(module, &node.nodes("elements"), way),
            "TSTypeOperator" => {
                let inner = node.node("typeAnnotation").filter(|_| node.text("operator").as_deref() == Some("readonly"));
                self.shape(module, inner?, way)
            }
            "TSUnionType" => {
                let stated = node.nodes("types").into_iter().filter(|member| !matches!(member.kind(), "TSUndefinedKeyword" | "TSNullKeyword"));
                self.all(module, &stated.collect::<Vec<_>>(), way)
            }
            "TSTypeReference" => self.reference(module, node, way),
            "TSInterfaceDeclaration" | "TSIntersectionType" | "TSTypeLiteral" => self.object_type(module, node, way),
            "ObjectExpression" => {
                let value = property_value(node, way.steps.first())?;
                self.shape(module, value, &way.along(way.steps[1..].to_vec()))
            }
            "ArrayPattern" | "AssignmentPattern" | "ObjectPattern" => {
                let (node, steps) = pattern_route(node, way.steps.clone())?;
                self.shape(module, node, &way.along(steps))
            }
            "Identifier" => self.named(module, node, Role::Value, way),
            "MemberExpression" if namespace_import(module, node).is_some() => self.named(module, node, Role::Value, way),
            "MemberExpression" => self.shape(module, node.node("object")?, &way.through(member_step(node)?)),
            "CallExpression" if way.steps.is_empty() && builds_array(module.scopes, node) => Some(true),
            "CallExpression" => self.named(module, node.node("callee")?, Role::Called, way),
            "AwaitExpression" => self.shape(module, node.node("argument")?, &Way { awaited: true, steps: way.steps.clone() }),
            "ConditionalExpression" => self.all(module, &[node.node("consequent")?, node.node("alternate")?], way),
            "LogicalExpression" if node.text("operator").as_deref() != Some("&&") => {
                self.all(module, &[node.node("left")?, node.node("right")?], way)
            }
            "TSAsExpression" | "TSTypeAssertion" => self.asserted(module, node, way),
            "ChainExpression" | "TSNonNullExpression" | "TSSatisfiesExpression" => self.shape(module, node.node("expression")?, way),
            _ => None,
        }
    }
}

pub fn is_declared_array(module: Module, node: Option<Node>) -> bool {
    node.and_then(|node| Search::default().shape(module, node, &Way::default())) == Some(true)
}
