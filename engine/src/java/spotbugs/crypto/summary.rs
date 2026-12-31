//! What the whole run stores in each `String`, `boolean`, `int` or `Integer` field, as SpotBugs sums it up before it reads the code: a
//! field holds a known value when every store of every class gives that value (an initializer, `x = ..`, `this.x = ..`,
//! `o.x = ..`, in a constructor, an initializer block, a method or a lambda), measured on test code. A compound
//! store or a value nobody knows spoils it, and so does the default of an instance field that a constructor not
//! starting with `this(...)` may leave unset: one that has no initializer, is not set by an initializer block, and
//! is not set anywhere in that constructor's own code. A static field's default does not count. A field Lombok
//! may set, or one nothing stores into, holds nothing known.
//!
//! Findings of a call on a line where an argument reads a field wait until every file is read.
use super::super::Context;
use super::super::dumb::ranges::fields::lombok_sets;
use super::super::fields::field_key;
use super::super::observed::field_stores;
use super::algorithms::{BLOCKS, Use, hit, hits, names_block};
use super::values::{Held, Key, held, loaded};
use crate::engine::finding::Finding;
use crate::engine::source::{ancestor, children, parent};
use crate::java::helpers::{declarators, has_modifier};
use crate::java::types::model::flag;
use std::collections::HashMap;
use std::sync::Mutex;
use tree_sitter::Node;

/// The calls of one line of a method, with their findings made but for message and priority, by pattern.
pub struct Waiting {
    pub calls: Vec<(Use, Held)>,
    /// Where DES_USAGE and TDES_USAGE may find the name of their cipher, see `Named`.
    pub named: Vec<Named>,
    pub findings: Vec<Finding>,
}

/// What a cipher or key generator call hands DES_USAGE: DES_USAGE reads the string constants a method loads, so an
/// instance field, or a static field of another class with an initializer, gives it nothing.
pub enum Named {
    Text(String),
    /// A field read in the class named second.
    Field(Key, String),
}

/// How a field is stored to, as DES_USAGE tells apart.
#[derive(Clone, Copy, PartialEq)]
enum Store {
    /// A static field's initializer, seen by the class that declares it.
    Initializer,
    /// A static initializer block, seen by every class.
    Block,
}

#[derive(Default)]
pub struct Fields {
    /// Per static field: how each store to it is made and the string constants it loads.
    constants: Mutex<HashMap<Key, Vec<(Store, Vec<String>)>>>,
    /// Per field: each value stored, `None` for one nobody knows.
    stores: Mutex<HashMap<Key, Vec<Option<String>>>>,
    /// Per field declared in the run: whether something else than the stores may give it its value.
    open: Mutex<HashMap<Key, bool>>,
    waiting: Mutex<Vec<Waiting>>,
}

/// The field types whose values are followed: strings, and the flags of `super::super::tls::values`.
const TYPES: &[&str] = &[
    "String",
    "java.lang.String",
    "boolean",
    "int",
    "Integer",
    "java.lang.Integer",
];

fn writes_in(context: &Context, code: Node, key: &Key) -> bool {
    let mut found = false;
    let mut stack = vec![code];
    while let Some(node) = stack.pop() {
        if found || (node != code && matches!(node.kind(), "class_body" | "lambda_expression")) {
            continue;
        }
        if node.kind() == "assignment_expression"
            && node
                .child_by_field_name("left")
                .and_then(|left| field_key(context, left))
                .as_ref()
                == Some(key)
        {
            found = true;
        }
        stack.extend(children(node));
    }
    found
}

/// Whether the default of an instance field may reach a reader, as `Fields` says.
fn defaulted(context: &Context, body: Node, key: &Key) -> bool {
    let members = super::super::place::members(body);
    if members
        .iter()
        .any(|member| member.kind() == "block" && writes_in(context, *member, key))
    {
        return false;
    }
    let constructors: Vec<Node> = members
        .into_iter()
        .filter(|member| member.kind().ends_with("constructor_declaration"))
        .collect();
    constructors.is_empty()
        || constructors.iter().any(|constructor| {
            !super::super::classes::lines::delegates(*constructor) && !writes_in(context, *constructor, key)
        })
}

impl Fields {
    /// Notes the `String` fields the file declares and every value it stores in one.
    pub fn note(&self, context: &Context) {
        let mut open = Vec::new();
        for (own, class) in &context.classes {
            let body = class
                .child_by_field_name("body")
                .or_else(|| children(*class).into_iter().find(|part| part.kind() == "class_body"));
            let Some(body) = body.filter(|_| class.kind() != "interface_declaration") else {
                continue;
            };
            for member in super::super::place::members(body)
                .into_iter()
                .filter(|member| member.kind() == "field_declaration")
            {
                if !member
                    .child_by_field_name("type")
                    .is_some_and(|kind| TYPES.contains(&context.text(kind)))
                {
                    continue;
                }
                let lombok = lombok_sets(context, *class, member);
                for declarator in declarators(member) {
                    let Some(name) = declarator.child_by_field_name("name") else {
                        continue;
                    };
                    let key = (own.clone(), context.text(name).to_string());
                    let set = has_modifier(member, "static")
                        || declarator.child_by_field_name("value").is_some()
                        || !defaulted(context, body, &key);
                    open.push((key, lombok || !set));
                }
            }
        }
        let mut stored = Vec::new();
        for (key, values) in field_stores(context).iter() {
            let typed = context
                .resolver
                .index
                .field(&key.0, &key.1)
                .is_some_and(|(_, field)| TYPES.contains(&field.kind.name().as_str()));
            if !typed {
                continue;
            }
            for value in values {
                let compound = parent(*value)
                    .filter(|holder| holder.kind() == "assignment_expression")
                    .and_then(|holder| holder.child_by_field_name("operator"))
                    .is_some_and(|operator| context.text(operator) != "=");
                let text = match held(context, *value) {
                    Held::Text(text) if !compound => Some(text),
                    _ => None,
                };
                stored.push((key.clone(), text));
            }
        }
        let mut constants = Vec::new();
        for (key, values) in field_stores(context).iter() {
            let fixed = context.resolver.index.field(&key.0, &key.1).is_some_and(|(_, field)| {
                field.flags & flag::STATIC != 0 && TYPES.contains(&field.kind.name().as_str())
            });
            if !fixed {
                continue;
            }
            for value in values {
                let store = if parent(*value).is_some_and(|holder| holder.kind() == "variable_declarator") {
                    Store::Initializer
                } else if ancestor(
                    *value,
                    &[
                        "static_initializer",
                        "method_declaration",
                        "constructor_declaration",
                        "lambda_expression",
                        "class_body",
                    ],
                )
                .is_some_and(|code| code.kind() == "static_initializer")
                {
                    Store::Block
                } else {
                    continue;
                };
                constants.push((key.clone(), store, loaded(context, *value)));
            }
        }
        {
            let mut all = self.constants.lock().expect("fields");
            for (key, store, texts) in constants {
                all.entry(key).or_default().push((store, texts));
            }
        }
        self.open.lock().expect("fields").extend(open);
        let mut stores = self.stores.lock().expect("fields");
        for (key, text) in stored {
            stores.entry(key).or_default().push(text);
        }
    }

    pub fn wait(&self, waiting: Waiting) {
        self.waiting.lock().expect("fields").push(waiting);
    }

    /// Whether a static field read in the class `own` has a store that loads the cipher, `DES` or `DESede`.
    fn named(&self, key: &Key, own: &str, cipher: &str) -> bool {
        let all = self.constants.lock().expect("fields");
        all.get(key).is_some_and(|stores| {
            stores.iter().any(|(store, texts)| {
                (*store == Store::Block || key.0 == own) && texts.iter().any(|text| names_block(text, cipher))
            })
        })
    }

    fn value(&self, key: &Key) -> Option<String> {
        if self.open.lock().expect("fields").get(key) != Some(&false) {
            return None;
        }
        let stores = self.stores.lock().expect("fields");
        let values = stores.get(key)?;
        let first = values.first()?.clone()?;
        values
            .iter()
            .all(|value| value.as_deref() == Some(first.as_str()))
            .then_some(first)
    }

    /// Reports the waiting findings whose fields turned out to hold a string that makes them.
    pub fn settle(&self, out: &mut Vec<Finding>) {
        let waiting: Vec<Waiting> = self.waiting.lock().expect("fields").drain(..).collect();
        for waiting in waiting {
            out.extend(waiting.made(&|key| self.value(key), &|key, own, cipher| self.named(key, own, cipher)));
        }
    }
}

impl Waiting {
    /// The findings of the calls, once per pattern and message, with what each field holds.
    pub fn made(
        self,
        field: &dyn Fn(&Key) -> Option<String>,
        named: &dyn Fn(&Key, &str, &str) -> bool,
    ) -> Vec<Finding> {
        let mut made: Vec<Finding> = Vec::new();
        for (used, value) in &self.calls {
            let text = match value {
                Held::Text(text) => Some(text.clone()),
                Held::Field(key) => field(key),
                Held::Unknown => None,
            };
            for hit in text
                .map_or_default(|text| hits(*used, &text))
                .into_iter()
                .filter(|hit| BLOCKS.iter().all(|block| block.0 != hit.pattern))
            {
                if made
                    .iter()
                    .any(|found| found.rule == hit.pattern && found.message == hit.message)
                {
                    continue;
                }
                let Some(skeleton) = self.findings.iter().find(|finding| finding.rule == hit.pattern) else {
                    continue;
                };
                made.push(Finding {
                    message: hit.message,
                    priority: Some(hit.priority),
                    arguments: Some(hit.arguments),
                    ..skeleton.clone()
                });
            }
        }
        for (pattern, cipher, priority) in BLOCKS {
            let loads = self.named.iter().any(|source| match source {
                Named::Text(text) => names_block(text, cipher),
                Named::Field(key, own) => named(key, own, cipher),
            });
            if loads && let Some(skeleton) = self.findings.iter().find(|finding| finding.rule == *pattern) {
                let hit = hit(pattern, &format!("{cipher} should be replaced with AES"), *priority);
                made.push(Finding {
                    message: hit.message,
                    priority: Some(hit.priority),
                    arguments: Some(hit.arguments),
                    ..skeleton.clone()
                });
            }
        }
        made
    }
}
