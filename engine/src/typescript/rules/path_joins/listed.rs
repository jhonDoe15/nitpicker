//! `listed-entries.mts`: a path segment that is an entry of a directory listing joined back onto that directory,
//! which cannot leave it.
mod helpers;

use super::Scope;
use super::references::{has_unsafe_object_references, is_only_iterated, write_count};
use super::sources::{FS_MODULES, is_module_call, safe_iteration_callback, uses_ordinary_encoding};
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::scope::{Def, DefKind};
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::test_assertions::unowned_async::nodes::imported_callee_name;
use helpers::helper_directory;
use oxc_semantic::SymbolId;

const LISTING_FUNCTIONS: [&str; 4] = ["readdir", "readdirSync", "opendir", "opendirSync"];
const ORDER_KEEPING_CALLBACKS: [&str; 3] = ["filter", "sort", "toSorted"];
const KEEPING_METHODS: [&str; 6] = ["filter", "sort", "toSorted", "slice", "reverse", "toReversed"];
const ITERATING_METHODS: [&str; 8] = [
    "map", "forEach", "filter", "flatMap", "some", "every", "find", "findLast",
];
const ENTRY_CALLBACK_PARAMETERS: usize = 3;
const MAX_STEPS: usize = 20;
const MAX_HELPERS: usize = 3;
const WRAPPER_KINDS: [&str; 5] = [
    "AwaitExpression",
    "TSAsExpression",
    "TSNonNullExpression",
    "TSSatisfiesExpression",
    "ChainExpression",
];
const ENTRY_DIRECTORIES: [&str; 2] = ["parentPath", "path"];

/// `unwrapOf`: an `await` gives its argument, the other wrappers their expression.
pub fn unwrap_of<'v>(mut node: Node<'v>, kinds: &[&str]) -> Node<'v> {
    while kinds.contains(&node.kind()) {
        let key = if node.is("AwaitExpression") {
            "argument"
        } else {
            "expression"
        };
        match node.node(key) {
            Some(inner) => node = inner,
            None => break,
        }
    }
    node
}

fn inner(node: Node) -> Node {
    unwrap_of(node, &WRAPPER_KINDS)
}

fn member_property_name(member: Node) -> Option<String> {
    member
        .node("property")
        .and_then(|property| property.name())
        .map(|name| name.into_owned())
}

fn plain_member<'v>(node: Option<Node<'v>>) -> Option<Node<'v>> {
    node.filter(|node| node.is("MemberExpression") && !node.flag("computed"))
}

fn single_definition<'s>(scope: &Scope<'_, '_, 's>, variable: SymbolId) -> Option<Def<'s>> {
    let mut definitions = scope.scopes.defs(variable);
    if definitions.len() == 1 {
        definitions.pop()
    } else {
        None
    }
}

fn single_binding<'s>(scope: &Scope<'_, '_, 's>, identifier: Node<'s>) -> Option<Node<'s>> {
    let variable = variable_of(scope.scopes, identifier)?;
    let definition = single_definition(scope, variable).filter(|definition| definition.kind == DefKind::Variable)?;
    let initialized = write_count(scope.scopes, variable) == 1 && !has_unsafe_object_references(scope.scopes, variable);
    if initialized {
        definition.node.node("init")
    } else {
        None
    }
}

fn first_definition<'s>(scope: &Scope<'_, '_, 's>, variable: SymbolId) -> Option<Def<'s>> {
    let mut definitions = scope.scopes.defs(variable);
    definitions.sort_by_key(|definition| (definition.kind != DefKind::Parameter, definition.name.start()));
    definitions.into_iter().next()
}

fn then_source<'s>(scope: &Scope<'_, '_, 's>, identifier: Node<'s>) -> Option<Node<'s>> {
    let variable = variable_of(scope.scopes, identifier)?;
    let definition = first_definition(scope, variable).filter(|definition| definition.kind == DefKind::Parameter)?;
    let callback = definition.node;
    let call = callback.parent().filter(|call| call.is("CallExpression"))?;
    let callee = plain_member(call.node("callee"))?;
    let first_argument = call.list("arguments").first().copied().flatten() == Some(callback);
    let first_param = callback.list("params").first().copied().flatten() == Some(definition.name);
    if !first_argument || !first_param || member_property_name(callee).as_deref() != Some("then") {
        return None;
    }
    if has_unsafe_object_references(scope.scopes, variable) {
        None
    } else {
        callee.node("object")
    }
}

fn is_empty_array(node: Option<Node>) -> bool {
    node.map(inner)
        .is_some_and(|node| node.is("ArrayExpression") && node.list("elements").is_empty())
}

#[derive(Default)]
struct Step<'v> {
    next: Option<Node<'v>>,
    directory: Option<Node<'v>>,
}

fn call_step<'s>(scope: &Scope<'_, '_, 's>, node: Node<'s>, helpers: usize) -> Step<'s> {
    let listing = node
        .node("callee")
        .and_then(|callee| imported_callee_name(callee, &scope.fs));
    if listing.is_some_and(|listing| LISTING_FUNCTIONS.contains(&listing.as_str()))
        && is_module_call(scope.scopes, node, FS_MODULES)
        && uses_ordinary_encoding(node)
    {
        return Step {
            next: None,
            directory: node.list("arguments").first().copied().flatten(),
        };
    }
    if node.node("callee").is_some_and(|callee| callee.is("Identifier")) && helpers < MAX_HELPERS {
        return Step {
            next: None,
            directory: helper_directory(scope, node, |listing| directory_within(scope, listing, helpers + 1)),
        };
    }
    let Some(callee) = plain_member(node.node("callee")) else {
        return Step::default();
    };
    let Some(method) = member_property_name(callee).filter(|method| KEEPING_METHODS.contains(&method.as_str())) else {
        return Step::default();
    };
    let callback = node.list("arguments").first().copied().flatten();
    let safe = callback.is_none_or(|callback| {
        !ORDER_KEEPING_CALLBACKS.contains(&method.as_str()) || safe_iteration_callback(scope.scopes, callback)
    });
    Step {
        next: if safe { callee.node("object") } else { None },
        directory: None,
    }
}

fn listing_step<'s>(scope: &Scope<'_, '_, 's>, expression: Node<'s>, helpers: usize) -> Step<'s> {
    let node = inner(expression);
    if node.is("Identifier") {
        return Step {
            next: then_source(scope, node).or_else(|| single_binding(scope, node)),
            directory: None,
        };
    }
    if node.is("ConditionalExpression") {
        if is_empty_array(node.node("alternate")) {
            return Step {
                next: node.node("consequent"),
                directory: None,
            };
        }
        return Step {
            next: if is_empty_array(node.node("consequent")) {
                node.node("alternate")
            } else {
                None
            },
            directory: None,
        };
    }
    if node.is("CallExpression") {
        call_step(scope, node, helpers)
    } else {
        Step::default()
    }
}

fn listed_directory_of<'s>(scope: &Scope<'_, '_, 's>, expression: Node<'s>) -> Option<Node<'s>> {
    directory_within(scope, expression, 0)
}

fn directory_within<'s>(scope: &Scope<'_, '_, 's>, expression: Node<'s>, helpers: usize) -> Option<Node<'s>> {
    let mut chain = vec![expression];
    let mut index = 0;
    while index < chain.len() {
        if chain.len() > MAX_STEPS {
            return None;
        }
        let step = listing_step(scope, chain[index], helpers);
        index += 1;
        match step.next {
            None => return step.directory,
            Some(next) => chain.push(next),
        }
    }
    None
}

fn iterated_collection<'s>(definition: &Def<'s>) -> Option<Node<'s>> {
    if definition.kind == DefKind::Variable {
        let declaration = definition.node.parent()?;
        let lp = declaration
            .parent()
            .filter(|lp| lp.is("ForOfStatement") && lp.node("left") == Some(declaration))?;
        return lp.node("right");
    }
    if definition.kind != DefKind::Parameter {
        return None;
    }
    let callback = definition.node;
    let call = callback.parent().filter(|call| call.is("CallExpression"))?;
    let callee = plain_member(call.node("callee"))?;
    if call.list("arguments").first().copied().flatten() != Some(callback) {
        return None;
    }
    let params = callback.list("params");
    let first = params.first().copied().flatten() == Some(definition.name);
    let iterates = member_property_name(callee).is_some_and(|method| ITERATING_METHODS.contains(&method.as_str()))
        && params.len() < ENTRY_CALLBACK_PARAMETERS;
    if first && iterates { callee.node("object") } else { None }
}

fn entry_identifier(segment: Node) -> Option<Node> {
    let node = inner(segment);
    if node.is("Identifier") {
        return Some(node);
    }
    let object = plain_member(Some(node))
        .and_then(|member| member.node("object"))
        .filter(|object| object.is("Identifier"))?;
    (member_property_name(node).as_deref() == Some("name")).then_some(object)
}

fn is_unreassigned(scope: &Scope, variable: SymbolId) -> bool {
    let parameter = first_definition(scope, variable).is_some_and(|definition| definition.kind == DefKind::Parameter);
    write_count(scope.scopes, variable) <= usize::from(!parameter)
}

struct Entry<'s> {
    variable: SymbolId,
    collection: Node<'s>,
}

fn entry_binding<'s>(scope: &Scope<'_, '_, 's>, segment: Node<'s>) -> Option<Entry<'s>> {
    let identifier = entry_identifier(segment)?;
    let variable = variable_of(scope.scopes, identifier)?;
    let definition = single_definition(scope, variable)?;
    if !is_unreassigned(scope, variable) {
        return None;
    }
    if inner(segment).is("MemberExpression") && has_unsafe_object_references(scope.scopes, variable) {
        return None;
    }
    Some(Entry {
        variable,
        collection: iterated_collection(&definition)?,
    })
}

#[derive(PartialEq)]
enum Part {
    Variable(SymbolId),
    Text(String),
}

fn stable_key(scope: &Scope, expression: Node) -> Option<Vec<Part>> {
    let mut names: Vec<String> = Vec::new();
    let mut current = expression;
    loop {
        let node = inner(current);
        if node.is("Literal") && matches!(node.get("value"), Value::Text(..)) && names.is_empty() {
            return Some(vec![
                Part::Text("Literal".to_string()),
                Part::Text(node.text("value")?.into_owned()),
            ]);
        }
        if node.is("Identifier") {
            let variable = variable_of(scope.scopes, node)?;
            let stable = is_unreassigned(scope, variable)
                && (names.is_empty() || !has_unsafe_object_references(scope.scopes, variable));
            if !stable {
                return None;
            }
            return Some(
                std::iter::once(Part::Variable(variable))
                    .chain(names.into_iter().rev().map(Part::Text))
                    .collect(),
            );
        }
        let member = plain_member(Some(node))?;
        names.push(member_property_name(member)?);
        current = member.node("object")?;
    }
}

fn is_entry_property(scope: &Scope, base: Node, entry: &Entry) -> bool {
    let Some(member) = plain_member(Some(inner(base))) else {
        return false;
    };
    let directory = member_property_name(member).is_some_and(|name| ENTRY_DIRECTORIES.contains(&name.as_str()));
    let object = member.node("object").filter(|object| object.is("Identifier"));
    directory && object.is_some_and(|object| variable_of(scope.scopes, object) == Some(entry.variable))
}

fn is_text_literal(node: Node) -> bool {
    node.is("Literal") && matches!(node.get("value"), Value::Text(..))
}

fn constant_initializer<'s>(scope: &Scope<'_, '_, 's>, identifier: Node<'s>) -> Option<Node<'s>> {
    let variable = variable_of(scope.scopes, identifier)?;
    let definition = single_definition(scope, variable).filter(|definition| definition.kind == DefKind::Variable)?;
    let declaration = definition.node.parent()?;
    let exported = declaration
        .parent()
        .is_some_and(|parent| parent.is("ExportNamedDeclaration"));
    let constant =
        declaration.text("kind").as_deref() == Some("const") && !exported && is_only_iterated(scope.scopes, variable);
    if constant { definition.node.node("init") } else { None }
}

fn is_text_list<'s>(scope: &Scope<'_, '_, 's>, expression: Node<'s>) -> bool {
    let bound = if expression.is("Identifier") {
        constant_initializer(scope, expression)
    } else {
        Some(expression)
    };
    let list = bound.and_then(|bound| {
        if bound.is("TSAsExpression") {
            bound.node("expression")
        } else {
            Some(bound)
        }
    });
    list.is_some_and(|list| {
        list.is("ArrayExpression")
            && list
                .list("elements")
                .into_iter()
                .all(|element| element.is_some_and(is_text_literal))
    })
}

pub fn is_listed_constant<'s>(scope: &Scope<'_, '_, 's>, segment: Node<'s>) -> bool {
    let entry = if inner(segment).is("Identifier") {
        entry_binding(scope, segment)
    } else {
        None
    };
    entry.is_some_and(|entry| is_text_list(scope, entry.collection))
}

/// `isEntryOfListedBase`: the segment is an entry (or its `.name`) of a listing of `base` itself.
pub fn is_entry_of_listed_base<'s>(scope: &Scope<'_, '_, 's>, base: Option<Node<'s>>, segment: Node<'s>) -> bool {
    let Some(base) = base else { return false };
    let Some(entry) = entry_binding(scope, segment) else {
        return false;
    };
    let Some(directory) = listed_directory_of(scope, entry.collection) else {
        return false;
    };
    if is_entry_property(scope, base, &entry) && inner(segment).is("MemberExpression") {
        return true;
    }
    matches!((stable_key(scope, directory), stable_key(scope, base)), (Some(left), Some(right)) if left == right)
}
