use super::{Lower, ordered};
use crate::context::state::facts::{Body, Declared, Step};
use crate::context::state::facts::{Field, Open, OwnerKind, Value};
use crate::typescript::rules::support::view::Node;
use std::collections::HashSet;

fn name_of(node: Node) -> Option<String> {
    match node.kind() {
        "Identifier" => node.text("name").map(|name| name.into_owned()),
        "PrivateIdentifier" => node.text("name").map(|name| format!("#{name}")),
        _ => None,
    }
}

struct Property<'v> {
    name: String,
    node: Node<'v>,
    value: Option<Node<'v>>,
    private: bool,
    constructor: bool,
}

pub(super) fn members(class: Node) -> Vec<Node> {
    class.node("body").map(|body| body.nodes("body")).unwrap_or_default()
}

fn hidden(node: Node, name: &str) -> bool {
    name.starts_with('#') || node.text("accessibility").is_some_and(|it| it == "private")
}

fn properties(class: Node) -> Vec<Property> {
    let mut found = Vec::new();
    for member in members(class) {
        if member.is("PropertyDefinition") {
            if let Some(name) = member.node("key").and_then(name_of) {
                let private = hidden(member, &name);
                let value = member.node("value");
                found.push(Property {
                    name,
                    node: member,
                    value,
                    private,
                    constructor: false,
                });
            }
        }
        if member.text("kind").is_some_and(|kind| kind == "constructor") {
            let parameters = member
                .node("value")
                .map(|value| value.nodes("params"))
                .unwrap_or_default();
            for property in parameters.into_iter().filter(|it| it.is("TSParameterProperty")) {
                let parameter = property.node("parameter");
                let bound = parameter.and_then(|it| it.node("left").or(Some(it)));
                if let Some(name) = bound.and_then(name_of) {
                    let private = hidden(property, &name);
                    found.push(Property {
                        name,
                        node: property,
                        value: bound,
                        private,
                        constructor: true,
                    });
                }
            }
        }
    }
    found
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
    class_parts(lower, class).0
}

type Parts = (Declared, HashSet<String>, HashSet<String>, HashSet<u32>);

pub fn class_parts(mut lower: Lower, class: Node) -> Parts {
    let name = class
        .node("id")
        .and_then(name_of)
        .unwrap_or_else(|| "<anonymous>".to_string());
    lower.owner = name.clone();
    let properties = properties(class);
    lower.fields = properties.iter().map(|property| property.name.clone()).collect();
    if lower.whole {
        lower.outside = properties
            .iter()
            .filter(|it| !it.private)
            .map(|it| it.name.clone())
            .collect();
    }
    let line = lower.line(class);
    let mut initial = Body {
        name: "<fields>".to_string(),
        line,
        construction: true,
        ..Body::default()
    };
    let mut starts = Vec::new();
    for property in &properties {
        let start = property.value.map_or(Value::Null, |value| lower.value(value));
        if !property.constructor {
            property
                .value
                .into_iter()
                .for_each(|value| lower.expression(value, &mut initial.steps));
        }
        if property.value.is_some() {
            let field = property.name.clone();
            let line = lower.line(property.node);
            let value = start.clone();
            lower.written.insert(field.clone());
            initial.steps.push(Step::Write {
                field,
                line,
                value,
                other_instance: false,
            });
        }
        starts.push(start);
    }
    let mut bodies = vec![initial];
    for member in members(class) {
        let function = member.node("value").filter(|_| member.is("MethodDefinition"));
        let (method, block) = match (function, member.kind()) {
            (Some(function), _) => {
                let key = member.node("key").and_then(name_of).unwrap_or_default();
                let construction = key == "constructor";
                (
                    Some((if construction { "<init>".to_string() } else { key }, construction)),
                    Some(function),
                )
            }
            (None, "StaticBlock") => (Some(("<static>".to_string(), true)), Some(member)),
            _ => (None, None),
        };
        if let (Some((name, construction)), Some(block)) = (method, block) {
            bodies.push(lower.body(name, construction, block));
        }
    }
    bodies.append(&mut lower.deferred);
    let unlisted = lower.unaccounted(class);
    let fields = properties
        .iter()
        .zip(starts)
        .map(|(property, start)| {
            let silent = !lower.written.contains(&property.name);
            let unknown = unlisted.contains(&property.name).then_some(Open::Unrecognised);
            let found = open(class, property, lower.reflective, lower.whole)
                .or(unknown)
                .or(silent.then_some(Open::NeverWritten));
            Field {
                name: property.name.clone(),
                line: lower.line(property.node),
                declared: String::new(),
                initial: Some(start),
                open: found,
                shared: lower.shared.contains(&property.name),
            }
        })
        .collect();
    let extends = class.node("superClass").map(|it| lower.source(it).to_string());
    let declared = Declared {
        name,
        kind: OwnerKind::Class,
        line,
        extends,
        fields,
        bodies,
    };
    (declared, lower.written, lower.shared, lower.accounted)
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
    lower.owner = name.clone();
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
