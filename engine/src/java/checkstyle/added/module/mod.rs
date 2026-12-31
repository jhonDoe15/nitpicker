//! The modules of a project's configuration that the added checks answer, each with the properties, id and messages the
//! project gives it (`--checkstyle-modules`).
mod message;

use crate::java::java_regex;
use fancy_regex::Regex;
use serde::Deserialize;
use std::collections::HashMap;

pub use message::Message;

const CHECKS: &str = "com.puppycrawl.tools.checkstyle.checks.";

#[derive(Default, Deserialize)]
pub struct Module {
    pub name: String,
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    properties: HashMap<String, String>,
    #[serde(default)]
    messages: HashMap<String, String>,
}

impl Module {
    pub fn named(name: &str) -> Module {
        Module {
            name: name.to_string(),
            ..Module::default()
        }
    }

    /// What Checkstyle names the source of a finding: the check's class, and the id after it when the module has one.
    pub fn source(&self, package: &str) -> String {
        let id = self.id.as_ref().map_or_default(|id| format!("#{id}"));
        format!("{CHECKS}{package}.{}Check{id}", self.name)
    }

    pub fn text(&self, property: &str) -> Option<&str> {
        self.properties.get(property).map(String::as_str)
    }

    pub fn is_on(&self, property: &str, otherwise: bool) -> bool {
        self.text(property)
            .map_or(otherwise, |value| value.trim().eq_ignore_ascii_case("true"))
    }

    pub fn number(&self, property: &str, otherwise: i64) -> Option<i64> {
        self.text(property)
            .map_or(Some(otherwise), |value| value.trim().parse().ok())
    }

    /// The parts of a comma-separated value.
    pub fn list(&self, property: &str) -> Option<Vec<&str>> {
        let parts = self.text(property)?.split(',').map(str::trim);
        Some(parts.filter(|part| !part.is_empty()).collect())
    }

    /// Whether the module visits a token: an empty list stands for the default one.
    pub fn visits(&self, token: &str) -> bool {
        self.list("tokens")
            .is_none_or(|tokens| tokens.is_empty() || tokens.contains(&token))
    }

    /// The pattern of a property, which may match any part of a text; `Err` when the engine cannot read it for sure.
    pub fn pattern(&self, property: &str) -> Result<Option<Regex>, Unread> {
        self.text(property).map(compiled).transpose()
    }

    pub fn message(&self, message: Message, arguments: &[&str]) -> String {
        let written = self.messages.get(message.key).map_or(message.text, String::as_str);
        message::formatted(written, arguments)
    }
}

/// A value the engine cannot read the way Checkstyle does.
#[derive(Debug)]
pub struct Unread;

pub fn compiled(pattern: &str) -> Result<Regex, Unread> {
    let rust = java_regex::translated(pattern).ok_or(Unread)?;
    Regex::new(&rust).map_err(|_| Unread)
}
