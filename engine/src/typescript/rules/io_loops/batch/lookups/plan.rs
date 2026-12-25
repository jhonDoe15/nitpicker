//! `lookupPlan`: the parts of a finder's options a batched lookup reads: the one `where` key the loop item gives,
//! the other options that stay as they are, and the column that key matches.
use crate::typescript::rules::io_loops::batch::Ask;
use crate::typescript::rules::io_loops::batch::loops::LoopCall;
use crate::typescript::rules::io_loops::batch::loops::invariants::{
    Repeated, is_invariant, mentions, plain_chain_root,
};
use crate::typescript::rules::io_loops::batch::loops::result_uses::ResultKind;
use crate::typescript::rules::io_loops::batch::orm::OrmCall;
use crate::typescript::rules::io_loops::batch::orm::columns::Scalar;
use crate::typescript::rules::io_loops::batch::text::spliced;
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::types::tables::type_flags;

pub struct Site<'s, 'v> {
    pub call: Node<'v>,
    pub found: &'s LoopCall<'v>,
    pub orm: &'s OrmCall<'v>,
    pub repeated: Repeated<'v>,
    pub declarator: Node<'v>,
}

pub struct Lookup<'v> {
    pub kind: ResultKind,
    pub key_name: String,
    pub key_expression: Node<'v>,
    pub key_type: Scalar,
    pub value_type: Option<String>,
    call: Node<'v>,
    rename: (Node<'v>, &'static str),
    key_property: Node<'v>,
    key_text: fn(&str, &str) -> String,
}

impl Lookup<'_> {
    /// The call with the finder renamed and the key reading a chunk of keys.
    pub fn call_text(&self, text: &str, part: &str) -> String {
        let (property, rename) = self.rename;
        let edits = [
            ((property.start(), property.end()), rename.to_string()),
            (
                (self.key_property.start(), self.key_property.end()),
                (self.key_text)(&self.key_name, part),
            ),
        ];
        spliced(text, (self.call.start(), self.call.end()), &edits)
    }
}

pub struct KeyedWhere<'v> {
    pub key_property: Node<'v>,
    pub key_name: String,
    pub key_expression: Node<'v>,
}

/// What a finder needs from its options to batch: its new name, the keyed `where`, the result kind, whether the
/// other options fit, how the key reads a chunk, and the printed row type.
pub struct LookupPlan<'v> {
    pub callee: Node<'v>,
    pub keyed: Option<KeyedWhere<'v>>,
    pub kind: ResultKind,
    pub rename: &'static str,
    pub options_fit: bool,
    pub key_text: fn(&str, &str) -> String,
}

/// `plainProperty`: `name: value` or `name`, with a plain name key.
pub fn plain_property(node: Node) -> bool {
    node.is("Property")
        && node.text("kind").as_deref() == Some("init")
        && !node.flag("computed")
        && !node.flag("method")
        && node.node("key").is_some_and(|key| key.is("Identifier"))
        && node
            .node("value")
            .is_some_and(|value| !value.is("AssignmentPattern") && !value.is("TSEmptyBodyFunctionExpression"))
}

pub fn key_of(property: Node) -> String {
    property
        .node("key")
        .and_then(|key| key.name())
        .map(|name| name.into_owned())
        .unwrap_or_default()
}

fn properties_of(object: Node) -> Option<Vec<Node>> {
    let properties = object.nodes("properties");
    properties
        .iter()
        .all(|property| plain_property(*property))
        .then_some(properties)
}

/// `valueOf`: the value of the object's first plain property of this name.
pub fn value_of<'v>(object: Node<'v>, name: &str) -> Option<Node<'v>> {
    object
        .nodes("properties")
        .into_iter()
        .find(|property| plain_property(*property) && key_of(*property) == name)?
        .node("value")
}

/// `isItemChain`: a plain member chain from the loop item.
pub fn is_item_chain(node: Node, item: &str) -> bool {
    plain_chain_root(node).is_some_and(|root| root.is("Identifier") && root.name().as_deref() == Some(item))
}

fn is_text_literal(node: Node, text: &str) -> bool {
    node.is("Literal") && matches!(node.get("value"), Value::Text(..)) && node.text("value").as_deref() == Some(text)
}

/// `selectIncludes`: no `select`, or one that keeps the key.
pub fn select_includes(select: Option<Node>, key: &str) -> bool {
    let Some(select) = select else { return true };
    if select.is("ArrayExpression") {
        return select
            .list("elements")
            .into_iter()
            .flatten()
            .any(|element| is_text_literal(element, key));
    }
    select.is("ObjectExpression")
        && select.nodes("properties").into_iter().any(|property| {
            plain_property(property)
                && key_of(property) == key
                && property
                    .node("value")
                    .is_some_and(|value| value.is("Literal") && value.get("value") == Value::Bool(true))
        })
}

impl<'v> Ask<'_, '_, 'v> {
    /// `scalarOf`: the node's type is `string` or `number`.
    pub fn scalar_of(&self, node: Node) -> Option<Scalar> {
        let found = self.types.borrow_mut().type_at(node.start(), node.end())?;
        if found.flags & type_flags::STRING != 0 {
            return Some(Scalar::String);
        }
        (found.flags & type_flags::NUMBER != 0).then_some(Scalar::Number)
    }

    /// `keyedWhere`: a `where` object of plain properties where exactly one names the item, by a plain chain from
    /// it, and the others stay as they are.
    pub fn keyed_where(
        &self,
        found: &LoopCall<'v>,
        repeated: &Repeated<'v>,
        condition: Option<Node<'v>>,
    ) -> Option<KeyedWhere<'v>> {
        let properties = properties_of(condition.filter(|condition| condition.is("ObjectExpression"))?)?;
        let item = found.item.as_str();
        let keyed: Vec<Node> = properties
            .iter()
            .copied()
            .filter(|property| property.node("value").is_some_and(|value| mentions(value, item)))
            .collect();
        let key_property = keyed.first().copied().filter(|_| keyed.len() == 1)?;
        let key_expression = key_property.node("value").filter(|value| is_item_chain(*value, item))?;
        let others_stay = properties
            .iter()
            .filter(|property| **property != key_property)
            .all(|property| {
                property
                    .node("value")
                    .is_some_and(|value| is_invariant(self.scopes, value, repeated))
            });
        others_stay.then(|| KeyedWhere {
            key_property,
            key_name: key_of(key_property),
            key_expression,
        })
    }

    /// `optionsAllowed`: every option is plain and allowed, and every one but `where` stays as it is.
    pub fn options_allowed(&self, repeated: &Repeated<'v>, options: Node<'v>, allowed: &[&str]) -> bool {
        properties_of(options).is_some_and(|properties| {
            properties.iter().all(|property| {
                let key = key_of(*property);
                allowed.contains(&key.as_str())
                    && (key == "where"
                        || property
                            .node("value")
                            .is_some_and(|value| is_invariant(self.scopes, value, repeated)))
            })
        })
    }

    /// `resolvedLookup`.
    pub fn resolved_lookup(
        &self,
        site: &Site<'_, 'v>,
        plan: LookupPlan<'v>,
        value_type: impl FnOnce(&Self) -> Option<String>,
    ) -> Option<Lookup<'v>> {
        let keyed = plan.keyed?;
        let column = self.key_column(site.orm, &keyed.key_name)?;
        let unique = column.primary || column.unique;
        let fits = plan.options_fit && column.comparable && (plan.kind != ResultKind::Row || unique);
        if !fits || Some(column.scalar) != self.scalar_of(keyed.key_expression) {
            return None;
        }
        let property = plan.callee.node("property")?;
        Some(Lookup {
            kind: plan.kind,
            key_name: keyed.key_name,
            key_expression: keyed.key_expression,
            key_type: column.scalar,
            value_type: value_type(self),
            call: site.call,
            rename: (property, plan.rename),
            key_property: keyed.key_property,
            key_text: plan.key_text,
        })
    }
}
