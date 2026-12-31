//! What a finding says.
use super::child::Kind;
use crate::typescript::support::each_file::Told;
use oxc_span::Span;
use serde_json::{Map, json};

const NAMED: usize = 3;

pub struct Stale {
    pub at: Span,
    pub child: String,
    pub prop: String,
    pub value: String,
    pub setter: String,
    pub kind: Kind,
    /// The component further down that copies.
    pub through: Option<String>,
    /// The states that hold the old value, or what reads it once.
    pub copies: Vec<String>,
    pub subject: String,
    /// The state starts empty, so the value may be missing.
    pub empty: bool,
    pub field: Option<String>,
    /// The modal or drawer that keeps its content.
    pub keeper: Option<String>,
    /// The `key` on the element, which never changes.
    pub key: Option<String>,
    /// An Ant Design form with its own store in the same component.
    pub own_form: bool,
}

fn listed(copies: &[String]) -> String {
    let named: Vec<String> = copies.iter().take(NAMED).map(|name| format!("`{name}`")).collect();
    let more = if copies.len() > NAMED {
        format!(" and {} more", copies.len() - NAMED)
    } else {
        String::new()
    };
    named.join(", ") + &more
}

impl Stale {
    fn copying(&self) -> String {
        let who = self
            .through
            .as_ref()
            .map_or_else(|| "it".to_string(), |name| format!("`{name}`"));
        let first = self.copies.first().map_or("", String::as_str);
        let by = match &self.through {
            Some(name) => format!("in `{name}`, "),
            None => String::new(),
        };
        match self.kind {
            Kind::State => format!("{who} copies it into its own state ({})", listed(&self.copies)),
            Kind::HookForm => format!("{by}`{first}` reads its `defaultValues` once"),
            Kind::Formik | Kind::Mantine | Kind::Ant => format!("{by}`{first}` reads its `initialValues` once"),
            Kind::AntField => format!("{by}`{first}` reads its `initialValue` once"),
            Kind::Input => format!("{by}`{first}` reads its `defaultValue` once"),
        }
    }

    fn keyed(&self) -> String {
        let plain = self
            .value
            .chars()
            .all(|next| next.is_alphanumeric() || next == '_' || next == '.' || next == '?');
        match &self.field {
            Some(field) if plain => {
                let dot = if self.empty { "?." } else { "." };
                format!("`key={{{}{dot}{field}}}`", self.value)
            }
            _ => format!("a `key` that changes with `{}`, such as an id", self.value),
        }
    }

    fn fix(&self) -> String {
        if self.own_form {
            return "Call `form.setFieldsValue` with the new record when one is picked, because a `key` does not renew \
                    a form that has its own store."
                .to_string();
        }
        if let Some(key) = &self.key {
            return format!("Its `{key}` never changes, so give it {}.", self.keyed());
        }
        if let Some(keeper) = &self.keeper {
            return format!(
                "`{keeper}` keeps its content while closed: give it `destroyOnHidden`, or give the child {}.",
                self.keyed()
            );
        }
        let library = match self.kind {
            Kind::HookForm => ", or pass the record as `values`",
            Kind::Formik => ", or set `enableReinitialize`",
            Kind::Mantine => ", or call `form.setValues` when it changes",
            Kind::Ant | Kind::AntField => ", or call `form.setFieldsValue` when it changes",
            Kind::State | Kind::Input => ", or let it read the prop instead of a copy",
        };
        let keyed = self.keyed();
        if keyed.starts_with('`') {
            format!("Give it a `key` that follows the record, {keyed}{library}.")
        } else {
            format!("Give it {keyed}{library}.")
        }
    }

    pub fn told(&self) -> Told {
        let message = format!(
            "`{child}` keeps the first `{prop}` it gets: {copying} and stays mounted when `{setter}` picks another \
             one, so it goes on showing the old value. {fix}",
            child = self.child,
            prop = self.prop,
            copying = self.copying(),
            setter = self.setter,
            fix = self.fix(),
        );
        Told {
            message,
            data: Map::from_iter([("subject".to_string(), json!(self.subject))]),
        }
    }
}
