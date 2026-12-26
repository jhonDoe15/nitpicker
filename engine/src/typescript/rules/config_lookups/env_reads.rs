//! `env-reads` of the preset: which expression is an environment object and which variable a read names.
use super::{first_argument, string_value};
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::nodes::{name_or_empty, unwrap};
use crate::typescript::rules::support::scope::{Def, DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use std::borrow::Cow;

const WRAPPERS: [&str; 4] = [
    "TSNonNullExpression",
    "TSAsExpression",
    "TSSatisfiesExpression",
    "ChainExpression",
];
const GLOBAL_OBJECTS: [&str; 4] = ["globalThis", "global", "window", "self"];

pub fn bare(node: Node) -> Node {
    unwrap(node, &WRAPPERS)
}

/// `keyName`: a plain name, or the string a computed key holds.
pub fn key_name(computed: bool, key: Option<Node>) -> Option<String> {
    let key = key?;
    if !computed && key.is("Identifier") {
        key.name().map(Cow::into_owned)
    } else {
        string_value(Some(key))
    }
}

fn property_name(member: Node) -> Option<String> {
    key_name(member.flag("computed"), member.node("property"))
}

/// `constDefinition`: the one `const` declarator of the variable a name has where it is.
pub fn const_definition<'v>(scopes: &Scopes<'_, 'v>, identifier: Node<'v>) -> Option<Def<'v>> {
    let mut defs = scopes.defs(variable_of(scopes, identifier)?);
    let definition = (defs.len() == 1).then(|| defs.remove(0))?;
    let constant = definition
        .node
        .parent()
        .is_some_and(|declaration| declaration.text("kind").as_deref() == Some("const"));
    (definition.kind == DefKind::Variable && constant).then_some(definition)
}

pub struct EnvReads<'a, 'v, 's> {
    pub scopes: &'v Scopes<'a, 's>,
}

impl<'v> EnvReads<'_, 'v, '_> {
    fn is_global(&self, node: Node<'v>, wanted: &str) -> bool {
        node.is("Identifier")
            && node.name().as_deref() == Some(wanted)
            && variable_of(self.scopes, node).is_none_or(|variable| self.scopes.defs(variable).is_empty())
    }

    fn is_process(&self, node: Node<'v>) -> bool {
        let global_member = node.is("MemberExpression")
            && node.node("object").is_some_and(|object| {
                object.is("Identifier") && GLOBAL_OBJECTS.contains(&name_or_empty(Some(object)).as_str())
            })
            && property_name(node).as_deref() == Some("process");
        self.is_global(node, "process") || global_member
    }

    fn is_direct_env_object(&self, node: Node<'v>) -> bool {
        let plain = bare(node);
        if !plain.is("MemberExpression") || property_name(plain).as_deref() != Some("env") {
            return false;
        }
        let Some(owner) = plain.node("object").map(bare) else {
            return false;
        };
        let import_meta = owner.is("MetaProperty") && name_or_empty(owner.node("meta")) == "import";
        self.is_process(owner) || self.is_global(owner, "Bun") || import_meta
    }

    pub fn is_env_object(&self, node: Node<'v>) -> bool {
        let plain = bare(node);
        if !plain.is("Identifier") {
            return self.is_direct_env_object(plain);
        }
        let Some(definition) = const_definition(self.scopes, plain) else {
            return false;
        };
        let plain_id = definition.node.node("id").is_some_and(|id| id.is("Identifier"));
        plain_id
            && definition
                .node
                .node("init")
                .is_some_and(|init| self.is_direct_env_object(init))
    }

    fn is_deno_get(&self, call: Node<'v>) -> bool {
        let Some(callee) = call.node("callee").filter(|callee| callee.is("MemberExpression")) else {
            return false;
        };
        let Some(env) = callee.node("object").filter(|object| object.is("MemberExpression")) else {
            return false;
        };
        property_name(callee).as_deref() == Some("get")
            && property_name(env).as_deref() == Some("env")
            && env.node("object").is_some_and(|deno| self.is_global(deno, "Deno"))
            && call.list("arguments").len() == 1
    }

    fn env_variable_of(&self, node: Node<'v>) -> Option<String> {
        let plain = bare(node);
        if plain.is("MemberExpression") && plain.node("object").is_some_and(|object| self.is_env_object(object)) {
            return property_name(plain);
        }
        (plain.is("CallExpression") && self.is_deno_get(plain))
            .then(|| string_value(first_argument(plain)))
            .flatten()
    }

    fn destructured_name(&self, definition: &Def<'v>) -> Option<String> {
        let pattern = definition.node.node("id").filter(|id| id.is("ObjectPattern"))?;
        let entry = pattern
            .nodes("properties")
            .into_iter()
            .find(|property| property.is("Property") && property.node("value") == Some(definition.name))?;
        let init = definition.node.node("init")?;
        if self.is_env_object(init) {
            key_name(entry.flag("computed"), entry.node("key"))
        } else {
            None
        }
    }

    fn aliased_variable(&self, identifier: Node<'v>) -> Option<String> {
        let definition = const_definition(self.scopes, identifier)?;
        if definition.node.node("id").is_some_and(|id| id.is("Identifier")) {
            return definition.node.node("init").and_then(|init| self.env_variable_of(init));
        }
        self.destructured_name(&definition)
    }

    /// `envSubject`: the environment variable an expression reads, directly or through a `const` alias.
    pub fn subject(&self, node: Node<'v>) -> Option<String> {
        let plain = bare(node);
        self.env_variable_of(plain).or_else(|| {
            if plain.is("Identifier") {
                self.aliased_variable(plain)
            } else {
                None
            }
        })
    }
}
