//! `prismaCountEdits` and `typeormCountEdits`: the list query as a count, without the options that only shape the
//! rows.
use crate::typescript::rules::Context;
use crate::typescript::rules::query_rows::calls::TYPEORM;
use crate::typescript::rules::support::fixes::Edit;
use crate::typescript::rules::support::fixes::edits::{
    has_comment_in, is_closed_after, is_plain_object, key_name, text_of, token_char_after,
};
use crate::typescript::rules::support::nodes::name_of;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::rows::PRISMA;

const HOOKS: &[&str] = &["$use(", "$extends("];
const PRISMA_DROPPED: &[&str] = &["orderBy", "select", "include", "omit", "relationLoadStrategy"];
const TYPEORM_KEPT: &[&str] = &["where", "withDeleted"];
const TYPEORM_DROPPED: &[&str] = &["relations", "order", "loadEagerRelations", "select"];

/// The renamed query: the new method, and the edits inside the call.
pub struct Counted {
    pub method: &'static str,
    pub edits: Vec<Edit>,
}

/// The properties of the options a count keeps, `None` when an option is not known to leave the count as it is.
fn kept_properties<'v>(options: Node<'v>, kept: &[&str], dropped: &[&str]) -> Option<Vec<Node<'v>>> {
    if !is_plain_object(Some(options)) {
        return None;
    }
    let mut found = Vec::new();
    for property in options.nodes("properties") {
        let key = key_name(property)?;
        if kept.contains(&key.as_str()) {
            found.push(property);
        } else if !dropped.contains(&key.as_str()) {
            return None;
        }
    }
    Some(found)
}

/// The last argument of a call goes, with the comma around it; `None` where it or the one before it has parentheses,
/// or where a comment would go too.
fn without_last_argument(context: &Context, call: Node, last: Node, previous: Option<Node>) -> Option<Edit> {
    let closing = call.end() - 1;
    let (after, character) = token_char_after(context, last.end())?;
    if (character == ')' && after != closing) || previous.is_some_and(|previous| is_closed_after(context, previous)) {
        return None;
    }
    let start = previous.map_or(last.start(), |previous| previous.end());
    (!has_comment_in(context, start, closing)).then(|| Edit::remove(start, closing))
}

/// A comment of the options stands outside the kept properties, so the shorter options would lose it.
fn loses_comment(context: &Context, options: Node, kept: &[Node]) -> bool {
    let starts = kept.iter().map(|property| property.start()).chain([options.end()]);
    let ends = std::iter::once(options.start()).chain(kept.iter().map(|property| property.end()));
    ends.zip(starts).any(|(end, start)| has_comment_in(context, end, start))
}

/// The options with the kept properties alone; where none is left they go. `None` declines the count.
fn options_edits(context: &Context, call: Node, kept: &[Node]) -> Option<Vec<Edit>> {
    let arguments = call.nodes("arguments");
    let (options, before) = arguments.split_last()?;
    if kept.len() == options.nodes("properties").len() {
        return Some(Vec::new());
    }
    if kept.is_empty() {
        return without_last_argument(context, call, *options, before.last().copied()).map(|edit| vec![edit]);
    }
    if loses_comment(context, *options, kept) {
        return None;
    }
    let texts: Vec<&str> = kept.iter().map(|property| text_of(context, *property)).collect();
    let text = format!("{{ {} }}", texts.join(", "));
    Some(vec![Edit::replace(options.start(), options.end(), text)])
}

fn prisma_count(context: &Context, call: Node, callee: Node) -> Option<Counted> {
    let (_, scopes) = context.estree?;
    let arguments = call.nodes("arguments");
    if name_of(callee.node("property")).as_deref() != Some("findMany") || arguments.len() > 1 {
        return None;
    }
    let options = arguments.first().copied();
    let kept = match options {
        Some(options) => kept_properties(options, &["where"], PRISMA_DROPPED)?,
        None => Vec::new(),
    };
    let prisma = scopes
        .ask(|types| types.callee_family(call.start(), call.end()) == Some(PRISMA) && !types.project_mentions(HOOKS));
    let edits = match options {
        Some(_) if prisma => options_edits(context, call, &kept)?,
        _ => Vec::new(),
    };
    prisma.then_some(Counted { method: "count", edits })
}

fn loads_relations_of_selected(options: Node) -> bool {
    let keys: Vec<Option<String>> = options.nodes("properties").into_iter().map(key_name).collect();
    let has = |name: &str| keys.iter().any(|key| key.as_deref() == Some(name));
    has("select") && has("relations")
}

fn typeorm_count(context: &Context, call: Node, callee: Node) -> Option<Counted> {
    let (_, scopes) = context.estree?;
    let name = name_of(callee.node("property"))?;
    let method = match name.as_str() {
        "find" => "count",
        "findBy" => "countBy",
        _ => return None,
    };
    let receiver = callee.node("object")?;
    let arguments = call.nodes("arguments");
    if arguments.iter().any(|argument| argument.is("SpreadElement")) {
        return None;
    }
    let index = scopes.ask(|types| {
        let index = types.finder_index(call.start(), call.end())?;
        let fits = types.callee_family(call.start(), call.end()) == Some(TYPEORM)
            && types.has_property_at(receiver.start(), receiver.end(), method);
        fits.then_some(index)
    })?;
    if arguments.len() > index + 1 {
        return None;
    }
    let options = arguments.get(index).copied().filter(|_| method == "count");
    let edits = match options {
        Some(options) if loads_relations_of_selected(options) => return None,
        Some(options) => {
            let kept = kept_properties(options, TYPEORM_KEPT, TYPEORM_DROPPED)?;
            options_edits(context, call, &kept)?
        }
        None => Vec::new(),
    };
    Some(Counted { method, edits })
}

pub fn counted_query(context: &Context, call: Node) -> Option<Counted> {
    let callee = call
        .node("callee")
        .filter(|callee| callee.is("MemberExpression") && !callee.flag("computed"))?;
    let property = callee.node("property")?;
    let mut counted = prisma_count(context, call, callee).or_else(|| typeorm_count(context, call, callee))?;
    let rename = Edit::replace(property.start(), property.end(), counted.method);
    counted.edits.insert(0, rename);
    Some(counted)
}
