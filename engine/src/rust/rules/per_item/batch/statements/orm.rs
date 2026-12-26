use crate::rust::rules::per_item::batch::{Statement, sql};
use crate::rust::rules::per_item::queries::behind_locals;
use crate::rust::rules::support::{View, callee, calls, receiver};

const NARROWED: &[&str] = &["filter", "find_by_id", "find_related"];
const UNLIKE: &[&str] = &[
    "add_option",
    "any",
    "between",
    "contains",
    "cursor_by",
    "ends_with",
    "group_by",
    "gt",
    "gte",
    "is_in",
    "is_not_in",
    "like",
    "limit",
    "lock",
    "lock_exclusive",
    "lock_shared",
    "lt",
    "lte",
    "ne",
    "offset",
    "on_conflict",
    "or",
    "paginate",
    "starts_with",
];

fn names<'f>(view: &View<'f>, call: u32) -> Vec<&'f str> {
    let links = receiver(view, call)
        .map(|on| behind_locals(view, on))
        .unwrap_or_default();
    links
        .into_iter()
        .flat_map(|link| calls(view, link))
        .filter_map(|link| callee(view, link))
        .collect()
}

fn entity<'f>(view: &View<'f>, call: u32) -> Option<&'f str> {
    let base = *behind_locals(view, receiver(view, call)?).last()?;
    let path = view
        .field(base, "function")
        .filter(|function| view.kind(*function) == "scoped_identifier")?;
    let owner = view.text(view.field(path, "path")?);
    owner.strip_suffix("::Entity").unwrap_or(owner).rsplit("::").next()
}

pub fn plain(view: &View, call: u32) -> Option<String> {
    let found = names(view, call);
    let has = |name: &str| found.contains(&name);
    let verb = match callee(view, call)? {
        "insert" => "insert into",
        "exec" | "exec_with_returning" if has("insert") || has("insert_many") => "insert into",
        "exec" | "exec_with_returning" if has("update_many") || has("update") => "update",
        "exec" => "delete from",
        "update" | "save" => "update",
        "delete" => "delete from",
        _ => "select row from",
    };
    let lock = if has("lock_exclusive") || has("lock") {
        " for update"
    } else {
        ""
    };
    Some(format!("{verb} {}{lock} ", entity(view, call).unwrap_or("this_model")))
}

pub fn shape(view: &View, call: u32) -> Option<Statement> {
    let found = names(view, call);
    let has = |name: &str| found.contains(&name);
    if sql::marks_progress(&sql::plain(&plain(view, call)?)) || found.iter().any(|name| UNLIKE.contains(name)) {
        return None;
    }
    let equal = has("filter") && has("eq");
    match callee(view, call)? {
        "insert" => Some(Statement::Insert),
        "delete" => Some(Statement::Change),
        "exec" if has("insert") => Some(Statement::Insert),
        "exec" if has("delete_by_id") || has("delete_many") && equal => Some(Statement::Change),
        "one" | "all" => {
            let ordered = found.iter().any(|name| name.starts_with("order_by"));
            let keyed = equal || has("find_by_id") || has("find_related");
            let read = keyed && found.iter().any(|name| NARROWED.contains(name));
            (read && !(ordered && callee(view, call) == Some("one"))).then_some(Statement::Lookup)
        }
        _ => None,
    }
}
