mod properties;

use super::{Lower, ordered};
use crate::context::state::facts::{Body, Declared, Step};
use crate::context::state::facts::{Field, Open, OwnerKind, Value};
use crate::typescript::rules::support::view::Node;
use properties::{Property, properties};
use std::borrow::Cow;
use std::collections::HashSet;

fn name_of(node: Node) -> Option<String> {
    match node.kind() {
        "Identifier" => node.text("name").map(Cow::into_owned),
        "PrivateIdentifier" => node.text("name").map(|name| format!("#{name}")),
        _ => None,
    }
}

pub(super) fn members(class: Node) -> Vec<Node> {
    class.node("body").map_or_default(|body| body.nodes("body"))
}

fn open(class: Node, property: &Property, reflective: bool, whole: bool) -> Option<Open> {
    if !property.private && !whole {
        Some(Open::Visible)
    } else if !property.node.nodes("decorators").is_empty() || !class.nodes("decorators").is_empty() {
        Some(Open::Annotated)
    } else {
        reflective.then_some(Open::Reflective)
    }
}

pub fn class(lower: Lower, class: Node) -> Declared {
    class_parts(lower, class).declared
}

/// A class as lowered, with the fields its own code writes or shares and the nodes that account for them.
pub struct Parts {
    pub declared: Declared,
    pub written: HashSet<String>,
    pub shared: HashSet<String>,
    pub accounted: HashSet<u32>,
}

pub fn class_parts(mut lower: Lower, class: Node) -> Parts {
    let name = class
        .node("id")
        .and_then(name_of)
        .unwrap_or_else(|| "<anonymous>".to_string());
    lower.owner.clone_from(&name);
    let properties = properties(class);
    lower.fields = properties.iter().map(|property| property.name.clone()).collect();
    if lower.whole {
        let visible = properties.iter().filter(|it| !it.private);
        lower.outside = visible.map(|it| it.name.clone()).collect();
    }
    let line = lower.line(class);
    let mut bodies = vec![initial(&mut lower, line, &properties)];
    for member in members(class) {
        if let Some((name, block)) = body_of(member) {
            let construction = matches!(name.as_str(), "<init>" | "<static>");
            bodies.push(lower.body(name, construction, block));
        }
    }
    bodies.append(&mut lower.deferred);
    let unlisted = lower.unaccounted(class);
    let field = |property: &Property| {
        let silent = !lower.written.contains(&property.name);
        let unknown = unlisted.contains(&property.name).then_some(Open::Unrecognised);
        Field {
            name: property.name.clone(),
            line: lower.line(property.node),
            declared: String::new(),
            initial: Some(start(&lower, property)),
            open: open(class, property, lower.reflective, lower.whole)
                .or(unknown)
                .or(silent.then_some(Open::NeverWritten)),
            shared: lower.shared.contains(&property.name),
        }
    };
    let declared = Declared {
        name,
        kind: OwnerKind::Class,
        line,
        extends: class.node("superClass").map(|it| lower.source(it).to_string()),
        fields: properties.iter().map(field).collect(),
        bodies,
    };
    Parts {
        declared,
        written: lower.written,
        shared: lower.shared,
        accounted: lower.accounted,
    }
}

fn start(lower: &Lower, property: &Property) -> Value {
    property.value.map_or(Value::Null, |value| lower.value(value))
}

/// The body that gives the properties their first values.
fn initial(lower: &mut Lower, line: usize, properties: &[Property]) -> Body {
    let mut steps = Vec::new();
    for property in properties {
        let Some(written) = property.value else { continue };
        let value = start(lower, property);
        if !property.constructor {
            lower.expression(written, &mut steps);
        }
        lower.written.insert(property.name.clone());
        steps.push(Step::Write {
            field: property.name.clone(),
            line: lower.line(property.node),
            value,
            other_instance: false,
        });
    }
    Body {
        name: "<fields>".to_string(),
        line,
        construction: true,
        steps,
        ..Body::default()
    }
}

/// The name and the code of a method or a static block.
fn body_of(member: Node) -> Option<(String, Node)> {
    if member.is("StaticBlock") {
        return Some(("<static>".to_string(), member));
    }
    let function = member.node("value").filter(|_| member.is("MethodDefinition"))?;
    let name = member.node("key").and_then(name_of).unwrap_or_default();
    let name = if name == "constructor" {
        "<init>".to_string()
    } else {
        name
    };
    Some((name, function))
}

struct State<'v> {
    value: String,
    setter: Option<String>,
    initial: Option<Node<'v>>,
    node: Node<'v>,
}

fn state(declarator: Node) -> Option<State> {
    let call = declarator.node("init").filter(|init| init.is("CallExpression"))?;
    let callee = call.node("callee")?;
    let hook = name_of(callee).or_else(|| callee.node("property").and_then(name_of))?;
    let pattern = declarator
        .node("id")
        .filter(|id| hook == "useState" && id.is("ArrayPattern"))?;
    let elements = pattern.list("elements");
    let value = elements.first().copied().flatten().and_then(name_of)?;
    let setter = elements.get(1).copied().flatten().and_then(name_of);
    let initial = call.nodes("arguments").first().copied();
    Some(State {
        value,
        setter,
        initial,
        node: declarator,
    })
}

fn states(function: Node) -> Vec<State> {
    let Some(body) = function.node("body").filter(|body| body.is("BlockStatement")) else {
        return Vec::new();
    };
    let declarations = body.nodes("body").into_iter().filter(|it| it.is("VariableDeclaration"));
    declarations
        .flat_map(|it| it.nodes("declarations"))
        .filter_map(state)
        .collect()
}

fn function_name(function: Node) -> String {
    let declared = function.node("id").and_then(name_of);
    let mut current = function;
    let bound = std::iter::from_fn(move || {
        current = current.parent()?;
        Some(current)
    })
    .find(|holder| !holder.is("CallExpression"))
    .filter(|holder| holder.is("VariableDeclarator"))
    .and_then(|holder| holder.node("id"))
    .and_then(name_of);
    declared.or(bound).unwrap_or_else(|| "<anonymous>".to_string())
}

fn inner_functions(node: Node, out: &mut HashSet<String>) {
    for child in ordered(node) {
        match child.kind() {
            "FunctionDeclaration" => out.extend(child.node("id").and_then(name_of)),
            "VariableDeclarator" => {
                let function = child
                    .node("init")
                    .is_some_and(|init| init.kind().ends_with("FunctionExpression"));
                out.extend(child.node("id").filter(|_| function).and_then(name_of));
            }
            _ => {}
        }
        inner_functions(child, out);
    }
}

pub fn component(mut lower: Lower, function: Node) -> Option<Declared> {
    let states = states(function);
    if states.is_empty() {
        return None;
    }
    let name = function_name(function);
    lower.owner.clone_from(&name);
    lower.component = true;
    lower.fields = states.iter().map(|state| state.value.clone()).collect();
    lower.setters = states
        .iter()
        .filter_map(|state| Some((state.setter.clone()?, state.value.clone())))
        .collect();
    inner_functions(function, &mut lower.functions);
    let line = lower.line(function);
    let starts: Vec<Value> = states
        .iter()
        .map(|state| state.initial.map_or(Value::Null, |initial| lower.value(initial)))
        .collect();
    let mut initial = Body {
        name: "<fields>".to_string(),
        line,
        construction: true,
        ..Body::default()
    };
    for (state, start) in states.iter().zip(&starts) {
        let (field, line, value) = (state.value.clone(), lower.line(state.node), start.clone());
        initial.steps.push(Step::Write {
            field,
            line,
            value,
            other_instance: false,
        });
    }
    let render = lower.body("<render>".to_string(), false, function);
    let mut bodies = vec![initial, render];
    bodies.append(&mut lower.deferred);
    let unlisted = lower.unaccounted(function);
    let fields = states
        .iter()
        .zip(starts)
        .map(|(state, start)| Field {
            name: state.value.clone(),
            line: lower.line(state.node),
            declared: String::new(),
            initial: Some(start),
            open: (lower.passed.contains(&state.value).then_some(Open::PassedOn))
                .or(unlisted.contains(&state.value).then_some(Open::Unrecognised)),
            shared: lower.shared.contains(&state.value),
        })
        .collect();
    Some(Declared {
        name,
        kind: OwnerKind::Component,
        line,
        extends: None,
        fields,
        bodies,
    })
}
