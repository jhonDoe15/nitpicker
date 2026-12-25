use crate::engine::runner::parse;
use crate::rust::Rust;
use crate::rust::crates::Model;
use crate::rust::rules::crates::{definition, model_of};
use crate::rust::rules::serde::model::{Body, Field, Serde, Shape, head};
use crate::rust::rules::support::View;

const DEPTH: usize = 3;

const LISTS: &[&str] = &["Vec", "VecDeque", "HashSet", "BTreeSet"];

const WRAPS: &[&str] = &["Option", "Box", "Arc"];

const MAPS: &[&str] = &["HashMap", "BTreeMap", "IndexMap"];

const FREE: &[&str] = &["String", "str", "Value", "Option"];

const SAYS: &[&str] = &[
    "ok",
    "auth",
    "authed",
    "authenticated",
    "success",
    "successful",
    "succeeded",
    "failed",
    "failure",
    "fault",
    "status",
    "statuscode",
    "code",
    "retcode",
    "errcode",
    "errno",
    "errmsg",
    "reason",
    "detail",
    "details",
    "result",
    "problem",
    "issues",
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
        let list = view
            .field(target, "type_arguments")
            .map(|list| view.children(list))
            .unwrap_or_default();
        if WRAPS.contains(&name) {
            return list.first().is_some_and(|inner| success_only(view, *inner));
        }
        if MAPS.contains(&name) {
            return list
                .last()
                .is_some_and(|held| !FREE.iter().any(|free| view.text(*held).contains(free)));
        }
    }
    holds_no_error(view, &model_of(view.file), target, DEPTH).unwrap_or(false)
}

fn holds_no_error<'f>(view: &View<'f>, model: &Model<'f>, target: u32, depth: usize) -> Option<bool> {
    let (file, name) = definition(view, model, target)?;
    let file = parse(&file, &Rust)?;
    let defined = View::apart(&file);
    let serde = Serde::read(&defined);
    let container = serde.named(&name)?;
    let Body::Struct(Shape::Named(fields)) = &container.body else {
        return Some(false);
    };
    if !container.reads_itself() || container.name.contains("Err") || fields.is_empty() {
        return Some(false);
    }
    if fields.iter().any(|field| may_hold_error(&defined, field)) {
        return Some(false);
    }
    let model = Model::of(&file);
    let inner = fields.iter().filter_map(|field| held(&defined, field.ty));
    Some(
        depth == 0
            || !inner
                .into_iter()
                .any(|ty| holds_no_error(&defined, &model, ty, depth - 1) == Some(false)),
    )
}

fn held(view: &View, ty: u32) -> Option<u32> {
    if view.kind(ty) != "generic_type" {
        return Some(ty);
    }
    let path = head(view, ty)?;
    if !WRAPS.contains(&path.rsplit("::").next().unwrap_or(path)) {
        return Some(ty);
    }
    held(view, *view.children(view.field(ty, "type_arguments")?).first()?)
}

fn may_hold_error(view: &View, field: &Field) -> bool {
    let read = field.attributes.value("rename").unwrap_or(&field.name);
    let written = view.text(field.ty);
    let text = ["String", "str"].iter().any(|kind| written.contains(kind));
    let name = plain(read);
    field.attributes.has("flatten")
        || field.attributes.aliases().any(names_an_error)
        || names_an_error(read) && (text || !TEXTS.contains(&name.as_str()))
        || written.contains("Error")
}

pub fn names_an_error(read: &str) -> bool {
    says_failure(read) || TEXTS.contains(&plain(read).as_str())
}

pub fn says_failure(read: &str) -> bool {
    let name = plain(read);
    name.contains("error") || name.starts_with("err") || SAYS.contains(&name.as_str())
}

fn plain(read: &str) -> String {
    read.chars()
        .filter(|letter| letter.is_alphanumeric())
        .collect::<String>()
        .to_lowercase()
}
