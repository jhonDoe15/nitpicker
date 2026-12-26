//! `mapFix` (`map-fix.mts`): a lookup by a string key, repeated for every item, reads a `Map` (a `Set` for `some`)
//! that is built once before the loop.
mod shape;
mod slot;

use crate::typescript::rules::Context;
use crate::typescript::rules::repeated_runs::{member_name, some_node};
use crate::typescript::rules::repeated_work::{first_def, is_const_declarator};
use crate::typescript::rules::support::fixes::Edit;
use crate::typescript::rules::support::fixes::edits::{has_comment_in, is_declared, text_of};
use crate::typescript::rules::support::fixes::names::free_name;
use crate::typescript::rules::support::nodes::is_identifier;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::value_collections::costly_forms::lookup::read_only::is_assignment_target;
use crate::wording::capitalized;
use shape::{LookupShape, Method, lookup_shape};
use slot::insertion_slot;

const REDEFINERS: &[&str] = &["assign", "defineProperty", "defineProperties", "setPrototypeOf"];
const INDEX_NAMES: [&str; 4] = ["index", "position", "offset", "place"];

/// The declaration of the `const` list the lookup searches, when no other module can hold the list.
fn list_declaration<'v>(scopes: &Scopes<'_, 'v>, receiver: Node<'v>) -> Option<Node<'v>> {
    let definition = first_def(scopes, receiver)?;
    let declarator = definition.node;
    if definition.kind != DefKind::Variable || !is_const_declarator(declarator) || declarator.node("init").is_none() {
        return None;
    }
    let declaration = declarator.parent()?;
    declaration
        .parent()
        .is_none_or(|holder| !holder.is("ExportNamedDeclaration"))
        .then_some(declaration)
}

fn writes_key(node: Node, key: &str) -> bool {
    if node.is("MemberExpression") {
        return member_name(node).as_deref() == Some(key) && is_assignment_target(node);
    }
    let callee = node
        .is("CallExpression")
        .then(|| node.node("callee"))
        .flatten()
        .filter(|callee| callee.is("MemberExpression") && is_identifier(callee.node("object"), "Object"));
    callee
        .and_then(member_name)
        .is_some_and(|name| REDEFINERS.contains(&name.as_str()))
}

fn is_key_written(node: Node, key: &str) -> bool {
    let program = node.ancestors().last().unwrap_or(node);
    some_node(program, &mut |node| writes_key(node, key))
}

struct Plan<'p, 'v> {
    shape: &'p LookupShape<'v>,
    name: &'p str,
    item: &'p str,
}

impl Plan<'_, '_> {
    fn index_name(&self) -> &'static str {
        let taken = [self.name, &self.shape.parameter, &self.shape.list];
        INDEX_NAMES
            .into_iter()
            .find(|name| !taken.contains(name))
            .unwrap_or_default()
    }

    fn table_lines(&self, key: &str) -> Vec<String> {
        let LookupShape {
            method,
            list,
            parameter,
            ..
        } = self.shape;
        let name = self.name;
        if *method == Method::Some {
            return vec![
                format!("const {name} = new Set<string>();"),
                format!("for (const {parameter} of {list}) {{"),
                format!("  {name}.add({key});"),
                "}".to_string(),
            ];
        }
        let index = self.index_name();
        let (head, stored, kind) = if method.is_index() {
            (
                format!("for (const [{index}, {parameter}] of {list}.entries()) {{"),
                index,
                "number",
            )
        } else {
            (
                format!("for (const {parameter} of {list}) {{"),
                parameter.as_str(),
                self.item,
            )
        };
        let mut lines = vec![format!("const {name} = new Map<string, {kind}>();"), head];
        if method.keeps_first() {
            lines.push(format!("  if (!{name}.has({key})) {{"));
            lines.push(format!("    {name}.set({key}, {stored});"));
            lines.push("  }".to_string());
        } else {
            lines.push(format!("  {name}.set({key}, {stored});"));
        }
        lines.push("}".to_string());
        lines
    }

    fn lookup_text(&self, call: Node, value: &str) -> String {
        let name = self.name;
        if self.shape.method == Method::Some {
            return format!("{name}.has({value})");
        }
        if !self.shape.method.is_index() {
            return format!("{name}.get({value})");
        }
        let alone = call
            .parent()
            .is_some_and(|parent| parent.is("VariableDeclarator") || parent.is("ReturnStatement"));
        if alone {
            format!("{name}.get({value}) ?? -1")
        } else {
            format!("({name}.get({value}) ?? -1)")
        }
    }
}

/// The type of the items as the table's type names it; empty where the table doesn't hold them.
fn item_text(scopes: &Scopes, call: Node, shape: &LookupShape) -> Option<String> {
    let extent = |node: Node| (node.start(), node.end());
    scopes.ask(|types| {
        let item = types.keyed_item(
            extent(shape.receiver),
            (&shape.key, extent(shape.key_node)),
            extent(shape.value),
        )?;
        if shape.method == Method::Some || shape.method.is_index() {
            return Some(String::new());
        }
        types.written_type(&item, extent(call))
    })
}

fn table_base(shape: &LookupShape) -> String {
    let (list, key) = (&shape.list, capitalized(&shape.key));
    if shape.method == Method::Some {
        format!("{list}{key}Set")
    } else {
        format!("{list}By{key}")
    }
}

pub fn map_fix<'v>(context: &Context<'_, 'v>, call: Node<'v>) -> Option<Vec<Edit>> {
    let (_, scopes) = context.estree?;
    let shape = lookup_shape(call)?;
    let declaration = list_declaration(scopes, shape.receiver)?;
    if has_comment_in(context, call.start(), call.end()) {
        return None;
    }
    let slot = insertion_slot(context.file.text, call, declaration)?;
    let collection = if shape.method == Method::Some { "Set" } else { "Map" };
    if is_declared(scopes, slot.statement, collection) || is_key_written(call, &shape.key) {
        return None;
    }
    let item = item_text(scopes, call, &shape)?;
    let name = free_name(scopes, &[call, slot.statement], slot.statement, &table_base(&shape))?;
    let plan = Plan {
        shape: &shape,
        name: &name,
        item: &item,
    };
    let separator = format!("\n{}", slot.indent);
    let mut text = plan.table_lines(text_of(context, shape.key_node)).join(&separator);
    text.push_str(&separator);
    Some(vec![
        Edit::insert(slot.statement.start(), text),
        Edit::replace(
            call.start(),
            call.end(),
            plan.lookup_text(call, text_of(context, shape.value)),
        ),
    ])
}
