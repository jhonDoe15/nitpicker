//! `result-fields.mts`: the fields a result of a child process is read through.
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::runtime::processes::calls::outer::outer_value;
use crate::typescript::rules::runtime::processes::resolve::references_of;
use crate::typescript::rules::runtime::walk::name_of;
use crate::typescript::rules::support::view::Node;

/// `FieldUse`: a field name and the node that reads it.
pub struct FieldUse<'v> {
    pub field: String,
    pub node: Node<'v>,
}

fn member_field(node: Node) -> Option<FieldUse> {
    let parent = node
        .parent()
        .filter(|parent| parent.is("MemberExpression") && parent.node("object") == Some(node))?;
    let field = if parent.flag("computed") {
        None
    } else {
        name_of(parent.node("property"))
    }?;
    Some(FieldUse {
        field,
        node: outer_value(parent),
    })
}

fn reads_of<'v>(env: Env<'_, '_, 'v>, id: Node<'v>) -> Vec<Node<'v>> {
    let Some(name) = id.name() else { return Vec::new() };
    let reads = references_of(env, id, &name)
        .into_iter()
        .filter(|reference| reference.read || reference.as_type);
    reads.map(|reference| outer_value(reference.identifier)).collect()
}

fn pattern_fields<'v>(env: Env<'_, '_, 'v>, pattern: Node<'v>) -> Option<Vec<FieldUse<'v>>> {
    let mut uses = Vec::new();
    for property in pattern.nodes("properties") {
        let field = if property.is("Property") {
            name_of(property.node("key"))
        } else {
            None
        };
        let field = field.filter(|_| !property.flag("computed"))?;
        let value = property.node("value")?;
        let target = if value.is("AssignmentPattern") {
            value.node("left")?
        } else {
            value
        };
        let reads = if target.is("Identifier") {
            reads_of(env, target)
        } else {
            Vec::new()
        };
        uses.push(FieldUse {
            field: field.clone(),
            node: property,
        });
        uses.extend(reads.into_iter().map(|node| FieldUse {
            field: field.clone(),
            node,
        }));
    }
    Some(uses)
}

/// `resultFieldUses`: the fields read from the result a call gives, none when the result escapes or is unclear.
pub fn result_field_uses<'v>(env: Env<'_, '_, 'v>, call: Node<'v>) -> Option<Vec<FieldUse<'v>>> {
    let value = outer_value(call);
    if let Some(direct) = member_field(value) {
        return Some(vec![direct]);
    }
    let declarator = value
        .parent()
        .filter(|parent| parent.is("VariableDeclarator") && parent.node("init") == Some(value))?;
    let id = declarator.node("id")?;
    if id.is("ObjectPattern") {
        return pattern_fields(env, id);
    }
    if !id.is("Identifier") {
        return None;
    }
    reads_of(env, id).into_iter().map(member_field).collect()
}
