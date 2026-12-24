use crate::engine::runner::parse;
use crate::rust::Rust;
use crate::rust::rules::crates::definition;
use crate::rust::rules::serde::model::{Body, Container, Field, Serde, Shape, head};
use crate::rust::rules::support::View;

const LISTS: &[&str] = &["Vec", "VecDeque", "HashSet", "BTreeSet"];

const WRAPS: &[&str] = &["Option", "Box", "Arc"];

const MAPS: &[&str] = &["HashMap", "BTreeMap", "IndexMap"];

const FREE: &[&str] = &["String", "str", "Value", "Option"];

const SAYS: &[&str] = &[
    "ok", "auth", "authed", "authenticated", "success", "successful", "succeeded", "failed", "failure", "fault",
    "status", "statuscode", "code", "retcode", "errcode", "errno", "errmsg", "reason", "detail", "details", "result", "problem", "issues",
];

const TEXTS: &[&str] = &["message", "msg", "title", "description", "info"];

pub fn success_only(view: &View, target: u32) -> bool {
    if view.kind(target) == "array_type" {
        return true;
    }
    let Some(path) = head(view, target) else { return false };
    let name = path.rsplit("::").next().unwrap_or(path);
    if view.kind(target) == "generic_type" {
        if LISTS.contains(&name) {
            return true;
        }
        let list = view.field(target, "type_arguments").map(|list| view.children(list)).unwrap_or_default();
        if WRAPS.contains(&name) {
            return list.first().is_some_and(|inner| success_only(view, *inner));
        }
        if MAPS.contains(&name) {
            return list.last().is_some_and(|held| !FREE.iter().any(|free| view.text(*held).contains(free)));
        }
    }
    let Some((file, name)) = definition(view, target) else { return false };
    let Some(file) = parse(&file, &Rust) else { return false };
    let defined = View::apart(&file);
    let serde = Serde::read(&defined);
    let Some(container) = serde.named(&name) else { return false };
    let Body::Struct(Shape::Named(fields)) = &container.body else { return false };
    let inner = nested(&defined, &serde, fields);
    std::iter::once(container).chain(inner).all(|part| holds_no_error(&defined, part))
}

fn nested<'s>(view: &View, serde: &'s Serde, fields: &[Field]) -> Vec<&'s Container> {
    let names = fields.iter().map(|field| view.text(field.ty).trim_start_matches("Option<").trim_end_matches('>'));
    names.filter_map(|name| serde.named(name)).filter(|inner| matches!(inner.body, Body::Struct(Shape::Named(_)))).collect()
}

fn holds_no_error(view: &View, container: &Container) -> bool {
    let Body::Struct(Shape::Named(fields)) = &container.body else { return false };
    container.reads_itself()
        && !container.name.contains("Err")
        && !fields.is_empty()
        && !fields.iter().any(|field| may_hold_error(view, field))
}

fn may_hold_error(view: &View, field: &Field) -> bool {
    let read = field.attributes.value("rename").unwrap_or(&field.name);
    let written = view.text(field.ty);
    let text = ["String", "str"].iter().any(|kind| written.contains(kind));
    let name = plain(read);
    field.attributes.has("flatten")
        || names_an_error(read) && (text || !TEXTS.contains(&name.as_str()))
        || written.contains("Error")
}

pub fn names_an_error(read: &str) -> bool {
    let name = plain(read);
    name.contains("error")
        || name.starts_with("err")
        || SAYS.contains(&name.as_str())
        || TEXTS.contains(&name.as_str())
}

fn plain(read: &str) -> String {
    read.chars().filter(|letter| letter.is_alphanumeric()).collect::<String>().to_lowercase()
}
