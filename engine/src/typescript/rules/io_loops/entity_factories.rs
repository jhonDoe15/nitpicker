//! `isEntityFactory`: `repository.create(...)` of a TypeORM repository or entity manager, which builds an entity in
//! memory. Without types, a call named that way counts when what it returns is only read, filled and saved.
use crate::typescript::rules::effects::packages::package_from_path;
use crate::typescript::rules::effects::tags::words_of;
use crate::typescript::rules::held_scopes::estree_calls::{call_view, callee_name, is_function};
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::rules::writes::syntax::name_of;
use crate::typescript::types::nodes::parse_handle;
use crate::typescript::types::tables::kind as k;
use oxc_semantic::SymbolId;

const FACTORY_OWNERS: [&str; 2] = ["repo", "repository"];
const SINKS: [&str; 8] = [
    "save",
    "insert",
    "upsert",
    "merge",
    "persist",
    "remove",
    "softRemove",
    "recover",
];
const COLLECTORS: [&str; 2] = ["push", "unshift"];
const CALLBACKS: [&str; 2] = ["map", "flatMap"];
const EXECUTING: [&str; 3] = ["then", "catch", "finally"];
const WRAPPERS: [&str; 5] = [
    "ChainExpression",
    "TSNonNullExpression",
    "TSAsExpression",
    "TSSatisfiesExpression",
    "ArrayExpression",
];
const MAX_STEPS: usize = 200;

/// The nodes a value goes on to, none where it stays an entity; `None` where it may run as a query.
type Flow<'v> = Option<Vec<Node<'v>>>;

struct Walk<'c, 'a, 'v> {
    scopes: &'c Scopes<'a, 'v>,
    seen: Vec<SymbolId>,
}

fn method_of(call: Node) -> Option<String> {
    call.node("callee")
        .filter(|callee| callee.is("MemberExpression"))
        .and_then(callee_name)
}

fn member_flow<'v>(member: Node<'v>, node: Node<'v>) -> Flow<'v> {
    let name = name_of(member.node("property"))?;
    let called = member
        .parent()
        .is_some_and(|call| call.is("CallExpression") && call.node("callee") == Some(member));
    let read = member.node("object") == Some(node) && !member.flag("computed") && !EXECUTING.contains(&name.as_str());
    (read && (!called || COLLECTORS.contains(&name.as_str()))).then(Vec::new)
}

fn callback_flow(function: Node) -> Flow {
    let call = function.parent().filter(|call| call.is("CallExpression"))?;
    let method = method_of(call)?;
    (!function.flag("async") && CALLBACKS.contains(&method.as_str())).then(|| vec![call])
}

fn return_flow<'v>(node: Node<'v>, first: bool) -> Flow<'v> {
    let callback = node
        .ancestors()
        .find(|ancestor| is_function(*ancestor))
        .and_then(callback_flow);
    if callback.is_none() && !first {
        Some(Vec::new())
    } else {
        callback
    }
}

impl<'v> Walk<'_, '_, 'v> {
    fn reads_of(&mut self, name: Node<'v>) -> Flow<'v> {
        let variable = self.scopes.variable_by_name(&name.name()?, name.start())?;
        let definitions = self.scopes.defs(variable);
        let [definition] = definitions.as_slice() else {
            return None;
        };
        let holder = definition.node.parent().and_then(|declaration| declaration.parent());
        if definition.kind != DefKind::Variable || holder.is_some_and(|holder| holder.is("ExportNamedDeclaration")) {
            return None;
        }
        if self.seen.contains(&variable) {
            return Some(Vec::new());
        }
        self.seen.push(variable);
        let references = self
            .scopes
            .references(variable)
            .into_iter()
            .filter(|reference| !reference.write);
        Some(references.map(|reference| reference.identifier).collect())
    }

    fn argument_flow(&mut self, call: Node<'v>) -> Flow<'v> {
        let method = method_of(call)?;
        if SINKS.contains(&method.as_str()) {
            return Some(Vec::new());
        }
        let receiver = call
            .node("callee")?
            .node("object")
            .filter(|receiver| receiver.is("Identifier"))?;
        if COLLECTORS.contains(&method.as_str()) {
            self.reads_of(receiver)
        } else {
            None
        }
    }

    fn step(&mut self, node: Node<'v>, first: bool) -> Flow<'v> {
        let parent = node.parent()?;
        match parent.kind() {
            kind if WRAPPERS.contains(&kind) => Some(vec![parent]),
            "MemberExpression" => member_flow(parent, node),
            "ReturnStatement" => return_flow(node, first),
            "ArrowFunctionExpression" => callback_flow(parent),
            "UnaryExpression" => (parent.text("operator").as_deref() == Some("void")).then(Vec::new),
            "CallExpression" if parent.node("callee") != Some(node) => self.argument_flow(parent),
            "VariableDeclarator" => self.reads_of(parent.node("id").filter(|id| id.is("Identifier"))?),
            "AssignmentExpression" => self.reads_of(parent.node("left").filter(|left| left.is("Identifier"))?),
            _ => None,
        }
    }
}

/// `staysEntity`.
fn stays_entity<'v>(scopes: &Scopes<'_, 'v>, call: Node<'v>) -> bool {
    let mut walk = Walk {
        scopes,
        seen: Vec::new(),
    };
    let mut pending = vec![call];
    let mut index = 0;
    while let Some(node) = pending.get(index).copied() {
        let next = if index < MAX_STEPS {
            walk.step(node, index == 0)
        } else {
            None
        };
        let Some(next) = next else { return false };
        pending.extend(next);
        index += 1;
    }
    true
}

fn is_typeorm_factory(types: &mut Types, call: Node) -> bool {
    let declaration = types.resolved_declaration(k::CALL_EXPRESSION, call.start(), call.end());
    let Some(declaration) = declaration else { return false };
    let package = parse_handle(&declaration).and_then(|(_, _, path)| package_from_path(path));
    package.is_some_and(|name| name == "typeorm" || name == "@nestjs/typeorm")
        && types
            .owner_name(&declaration)
            .is_some_and(|owner| owner.ends_with("Repository") || owner.ends_with("EntityManager"))
}

pub fn is_entity_factory<'v>(types: &mut Types, scopes: &Scopes<'_, 'v>, call: Node<'v>) -> bool {
    let Some(view) = call_view(call).filter(|_| call.is("CallExpression")) else {
        return false;
    };
    let owner_word = view.owner().and_then(|owner| words_of(owner).pop());
    let factory = view.method.as_deref() == Some("create")
        && owner_word.is_some_and(|word| FACTORY_OWNERS.contains(&word.as_str()));
    factory
        && if types.asks_types() {
            is_typeorm_factory(types, call)
        } else {
            stays_entity(scopes, call)
        }
}
