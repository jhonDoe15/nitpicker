//! `usesOf` and `intlOnlyConstructed` (`fixes/reuse/hoist-uses.mts`): where a formatter is read, and whether the file
//! only ever builds formatters with `Intl`.
use crate::typescript::rules::Context;
use crate::typescript::rules::support::changed_uses::is_written;
use crate::typescript::rules::support::fixes::Edit;
use crate::typescript::rules::support::fixes::edits::removing_statement;
use crate::typescript::rules::support::nodes::name_of;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::value_caches::reuse::kinds::INTL_TYPES;
use crate::typescript::rules::value_caches::reuse::per_call::member_of;

const FORMATTER_METHODS: &[&str] = &[
    "compare",
    "format",
    "formatRange",
    "formatRangeToParts",
    "formatToParts",
    "of",
    "resolvedOptions",
    "segment",
    "select",
    "selectRange",
];
const TYPE_USES: &[&str] = &["TSTypeReference", "TSInterfaceHeritage", "TSClassImplements"];

pub struct Uses<'v> {
    pub sites: Vec<Node<'v>>,
    pub removal: Option<Edit>,
}

fn is_read_only_member(node: Node) -> bool {
    member_of(node).is_some_and(|member| {
        name_of(member.node("property")).is_some_and(|name| FORMATTER_METHODS.contains(&name.as_str()))
            && !is_written(member)
    })
}

fn local_uses<'v>(context: &Context, scopes: &Scopes<'_, 'v>, declarator: Node<'v>) -> Option<Uses<'v>> {
    let declaration = declarator.parent()?;
    let single = declaration.text("kind").as_deref() == Some("const")
        && declaration.nodes("declarations").len() == 1
        && declaration.parent().is_some_and(|parent| parent.is("BlockStatement"));
    let id = declarator.node("id").filter(|id| single && id.is("Identifier"))?;
    let reads: Vec<_> = scopes
        .references_with_types(scopes.declared_named(id)?)
        .into_iter()
        .filter(|reference| reference.identifier != id)
        .collect();
    let clean = !reads.is_empty()
        && reads
            .iter()
            .all(|reference| !reference.write && is_read_only_member(reference.identifier));
    let removal = removing_statement(context, declaration).filter(|_| clean)?;
    Some(Uses {
        sites: reads.into_iter().map(|reference| reference.identifier).collect(),
        removal: Some(removal),
    })
}

pub fn uses_of<'v>(context: &Context, scopes: &Scopes<'_, 'v>, call: Node<'v>) -> Option<Uses<'v>> {
    if is_read_only_member(call) {
        return Some(Uses {
            sites: vec![call],
            removal: None,
        });
    }
    let declarator = call
        .parent()
        .filter(|parent| parent.is("VariableDeclarator") && parent.node("init") == Some(call))?;
    local_uses(context, scopes, declarator)
}

fn is_type_use(identifier: Node) -> bool {
    identifier
        .ancestors()
        .find(|ancestor| !(ancestor.is("TSQualifiedName") || ancestor.is("MemberExpression")))
        .is_some_and(|holder| TYPE_USES.contains(&holder.kind()))
}

/// The use is the `Intl` of `new Intl.Name(...)` or `Intl.Name(...)`, or the `globalThis` before it.
fn is_construction_head(identifier: Node) -> bool {
    let owner = if name_of(Some(identifier)).as_deref() == Some("Intl") {
        Some(identifier)
    } else {
        member_of(identifier).filter(|member| name_of(member.node("property")).as_deref() == Some("Intl"))
    };
    let formatter = owner
        .and_then(member_of)
        .filter(|member| name_of(member.node("property")).is_some_and(|name| INTL_TYPES.contains(&name.as_str())));
    formatter.is_some_and(|formatter| {
        formatter.parent().is_some_and(|call| {
            (call.is("NewExpression") || call.is("CallExpression")) && call.node("callee") == Some(formatter)
        })
    })
}

pub fn intl_only_constructed(scopes: &Scopes) -> bool {
    ["Intl", "globalThis"].iter().all(|name| {
        scopes
            .through(name)
            .into_iter()
            .all(|identifier| is_type_use(identifier) || is_construction_head(identifier))
    })
}
