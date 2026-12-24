//! `analysis/imported/declared-types.mts`: the members of the type an expression is declared with, in this file or in
//! the ones it imports from.
use super::{Declared, Module, constant_value, declaration_of};
use crate::typescript::rules::security_values::is_function_node;
use crate::typescript::rules::signatures::name_of;
use crate::typescript::rules::support::nodes::unparenthesized_type;
use crate::typescript::rules::support::view::{Node, Value};

const MAX_STEPS: usize = 50;
const MAX_PARTS: usize = 200;

#[derive(Clone, PartialEq)]
enum Step {
    Element,
    Member(String),
}

/// A member with a name: what it is called, and whether it is declared as a plain `string`.
pub struct Member {
    pub name: String,
    pub is_string: bool,
}

pub enum DeclaredType {
    Library(String),
    Members(Vec<Member>),
}

/// What is done with a node that was reached, while the file that holds it is parsed.
type Visit<'v> = &'v mut dyn FnMut(Module, Node, Vec<Step>);

fn key_of(node: Node) -> Option<String> {
    let key = node.node("key").filter(|_| !node.flag("computed"))?;
    if !key.is("Literal") {
        return name_of(Some(key));
    }
    match key.get("value") {
        Value::Text(..) => key.text("value").map(|text| text.into_owned()),
        _ => key.text("raw").map(|text| text.into_owned()),
    }
}

fn member_step(node: Node) -> Option<Step> {
    if !node.flag("computed") {
        return name_of(node.node("property")).map(Step::Member);
    }
    let index = node.node("property").filter(|property| property.is("Literal"))?;
    matches!(index.get("value"), Value::Number(..)).then_some(Step::Element)
}

fn toward(step: Option<Step>, mut steps: Vec<Step>) -> Option<Vec<Step>> {
    steps.insert(0, step?);
    Some(steps)
}

fn past_element(mut steps: Vec<Step>) -> Option<Vec<Step>> {
    (steps.first() == Some(&Step::Element)).then(|| steps.remove(0))?;
    Some(steps)
}

fn is_const_assertion(node: Node) -> bool {
    let stated = node.node("typeAnnotation").filter(|stated| stated.is("TSTypeReference"));
    name_of(stated.and_then(|stated| stated.node("typeName"))).as_deref() == Some("const")
}

/// `patternRoute`: from a declared name or pattern to its type, the pattern around it or the value it takes apart.
fn pattern_route<'s>(imported: bool, node: Node<'s>, steps: Vec<Step>) -> Option<(Node<'s>, Vec<Step>)> {
    let stated = node.node("typeAnnotation").filter(|_| !node.is("AssignmentPattern"));
    if let Some(stated) = stated.and_then(|stated| stated.node("typeAnnotation")) {
        return Some((stated, steps));
    }
    let parent = node.parent().filter(|_| !imported)?;
    match parent.kind() {
        "AssignmentPattern" => Some((parent, steps)),
        "Property" => Some((parent.parent()?, toward(key_of(parent).map(Step::Member), steps)?)),
        "ArrayPattern" => Some((parent, toward(Some(Step::Element), steps)?)),
        "VariableDeclarator" => {
            let list = parent.parent()?;
            let holder = list.parent()?;
            if holder.is("ForOfStatement") && holder.node("left") == Some(list) {
                let steps = toward(Some(Step::Element), steps).filter(|_| !holder.flag("await"))?;
                return Some((holder.node("right")?, steps));
            }
            Some((parent.node("init")?, steps))
        }
        _ => None,
    }
}

/// The next node in the same file, for the kinds that do not name a declaration.
fn local_route<'s>(imported: bool, node: Node<'s>, steps: Vec<Step>) -> Option<(Node<'s>, Vec<Step>)> {
    match node.kind() {
        "TSArrayType" => Some((node.node("elementType")?, past_element(steps)?)),
        "TSTypeOperator" => {
            let readonly = node.text("operator").as_deref() == Some("readonly");
            Some((node.node("typeAnnotation").filter(|_| readonly)?, steps))
        }
        "TSUnionType" => {
            let types = node.nodes("types").into_iter();
            let stated: Vec<Node> =
                types.filter(|member| !matches!(member.kind(), "TSUndefinedKeyword" | "TSNullKeyword")).collect();
            let [value] = stated.as_slice() else { return None };
            Some((*value, steps))
        }
        "ArrayExpression" => {
            let elements = node.list("elements");
            let [Some(element)] = elements.as_slice() else { return None };
            Some((*element, past_element(steps).filter(|_| !element.is("SpreadElement"))?))
        }
        "MemberExpression" => Some((node.node("object")?, toward(member_step(node), steps)?)),
        "ArrayPattern" | "AssignmentPattern" | "ObjectPattern" => pattern_route(imported, node, steps),
        "TSAsExpression" => {
            let kept = if is_const_assertion(node) { "expression" } else { "typeAnnotation" };
            Some((node.node(kept)?, steps))
        }
        "ChainExpression" | "TSNonNullExpression" | "TSSatisfiesExpression" => Some((node.node("expression")?, steps)),
        _ => None,
    }
}

fn reference(module: Module, node: Node, steps: Vec<Step>, visit: Visit) -> Option<String> {
    let name = node.node("typeName")?;
    let text = name_of(Some(name)).unwrap_or_default();
    let argument = node.node("typeArguments").and_then(|arguments| arguments.nodes("params").into_iter().next());
    if let Some(argument) = argument {
        if text == "Readonly" {
            visit(module, argument, steps);
            return None;
        }
        if matches!(text.as_str(), "Array" | "ReadonlyArray") {
            visit(module, argument, past_element(steps)?);
            return None;
        }
    }
    let mut library = None;
    let name = Some(name).filter(|name| name.is("Identifier"))?;
    declaration_of(module, name, &mut |declared| match declared {
        Declared::Library(from) if steps.is_empty() => library = Some(from.to_string()),
        Declared::Here(module, definition) if definition.node.is("TSTypeAliasDeclaration") => {
            if let Some(stated) = definition.node.node("typeAnnotation") {
                visit(module, stated, steps.clone());
            }
        }
        Declared::Here(module, definition) if definition.node.is("TSInterfaceDeclaration") => {
            visit(module, definition.node, steps.clone());
        }
        _ => {}
    });
    library
}

/// `nextRoute`: visits what the node stands for, or gives the library its type comes from.
fn next(module: Module, node: Node, steps: Vec<Step>, visit: Visit) -> Option<String> {
    match node.kind() {
        "TSTypeReference" => return reference(module, node, steps, visit),
        "Identifier" => declaration_of(module, node, &mut |declared| {
            let Declared::Here(module, definition) = declared else { return };
            if let Some((node, steps)) = pattern_route(module.imported, definition.name, steps.clone()) {
                visit(module, node, steps);
            }
        }),
        "CallExpression" => {
            let callee = node.node("callee").filter(|callee| callee.is("Identifier"))?;
            declaration_of(module, callee, &mut |declared| {
                let Declared::Here(module, definition) = declared else { return };
                let named = Some(definition.node).filter(|node| is_function_node(*node));
                let called = named.or_else(|| constant_value(definition)).filter(|called| is_function_node(*called));
                let stated = called.and_then(|called| called.node("returnType"));
                if let Some(stated) = stated.and_then(|stated| stated.node("typeAnnotation")) {
                    visit(module, stated, steps.clone());
                }
            });
        }
        _ => {
            let (node, steps) = local_route(module.imported, node, steps)?;
            visit(module, node, steps);
        }
    }
    None
}

fn is_object_type(node: Node) -> bool {
    matches!(node.kind(), "TSInterfaceDeclaration" | "TSIntersectionType" | "TSTypeLiteral")
}

fn parts_of(node: Node) -> Option<Vec<Node>> {
    match node.kind() {
        "TSIntersectionType" => Some(node.nodes("types")),
        "TSInterfaceDeclaration" => node.nodes("extends").is_empty().then(|| node.node("body").map(|body| body.nodes("body")))?,
        _ => Some(node.nodes("members")),
    }
}

/// `membersOf`: calls `found` with every member of an object type, or gives false when a part of it is not known.
fn members(module: Module, node: Node, left: &mut usize, found: &mut dyn FnMut(Module, Node)) -> bool {
    let node = unparenthesized_type(node);
    if *left == 0 {
        return false;
    }
    *left -= 1;
    if matches!(
        node.kind(),
        "TSCallSignatureDeclaration"
            | "TSConstructSignatureDeclaration"
            | "TSIndexSignature"
            | "TSMethodSignature"
            | "TSPropertySignature"
    ) {
        found(module, node);
        return true;
    }
    if is_object_type(node) {
        return parts_of(node).is_some_and(|parts| parts.into_iter().all(|part| members(module, part, left, found)));
    }
    let mut known = false;
    next(module, node, Vec::new(), &mut |module, node, _| known = members(module, node, left, found));
    known
}

fn named_member(node: Node) -> Option<Member> {
    let name = key_of(node).filter(|_| matches!(node.kind(), "TSPropertySignature" | "TSMethodSignature"))?;
    let stated = node.node("typeAnnotation").and_then(|stated| stated.node("typeAnnotation"));
    Some(Member { name, is_string: stated.is_some_and(|stated| unparenthesized_type(stated).is("TSStringKeyword")) })
}

fn object_type(module: Module, node: Node, steps: Vec<Step>, left: usize) -> Option<DeclaredType> {
    let Some((step, rest)) = steps.split_first() else {
        let mut listed = Vec::new();
        let known = members(module, node, &mut MAX_PARTS.clone(), &mut |_, member| listed.extend(named_member(member)));
        return known.then_some(DeclaredType::Members(listed));
    };
    let (mut answer, mut first) = (None, true);
    let known = members(module, node, &mut MAX_PARTS.clone(), &mut |module, member| {
        let named = named_member(member).is_some_and(|named| *step == Step::Member(named.name));
        if !named || !std::mem::take(&mut first) || !member.is("TSPropertySignature") {
            return;
        }
        if let Some(stated) = member.node("typeAnnotation").and_then(|stated| stated.node("typeAnnotation")) {
            answer = reached(module, stated, rest.to_vec(), left);
        }
    });
    answer.filter(|_| known)
}

fn reached(module: Module, node: Node, steps: Vec<Step>, left: usize) -> Option<DeclaredType> {
    let left = left.checked_sub(1)?;
    let node = unparenthesized_type(node);
    if is_object_type(node) {
        return object_type(module, node, steps, left);
    }
    let mut answer = None;
    let library = next(module, node, steps, &mut |module, node, steps| answer = reached(module, node, steps, left));
    library.map(DeclaredType::Library).or(answer)
}

/// `declaredTypeOf`.
pub fn declared_type_of(module: Module, expression: Node) -> Option<DeclaredType> {
    reached(module, expression, Vec::new(), MAX_STEPS)
}
