//! `logger-origins.mts` and `module-references.mts` without types and with them: the pino, bunyan or winston logger a receiver
//! comes from, followed through `const` aliases and `.child()` calls to the factory call that made it.
use super::formats::{Splat, splat_of};
use crate::typescript::rules::security_values::{defs, static_key, unwrapped};
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::writes::imports::{ImportedBinding, imported_bindings, loaded_module};
use std::collections::HashMap;

const DEPTHS: usize = 8;
const DEFAULT: &str = "default";

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Library {
    Pino,
    Bunyan,
    Winston,
}

pub const LIBRARIES: [Library; 3] = [Library::Pino, Library::Bunyan, Library::Winston];

impl Library {
    pub fn name(self) -> &'static str {
        match self {
            Library::Pino => "pino",
            Library::Bunyan => "bunyan",
            Library::Winston => "winston",
        }
    }
}

pub struct Logger {
    pub library: Library,
    pub splat: Splat,
}

pub struct Origins<'c, 'a, 's> {
    pub scopes: &'c Scopes<'a, 's>,
    pub imports: HashMap<String, ImportedBinding>,
}

fn destructured_name(pattern: Node, name: &str) -> Option<String> {
    if !pattern.is("ObjectPattern") {
        return None;
    }
    let property = pattern.nodes("properties").into_iter().find(|entry| {
        entry.is("Property")
            && entry
                .node("value")
                .is_some_and(|value| value.is("Identifier") && value.name().as_deref() == Some(name))
    })?;
    static_key(property)
}

impl<'c, 'a, 's> Origins<'c, 'a, 's> {
    pub fn of(scopes: &'c Scopes<'a, 's>, program: Node<'s>) -> Self {
        Origins {
            scopes,
            imports: imported_bindings(program),
        }
    }

    /// `aliasHop`: the initializer a name's first definition gives it, and the key it destructures.
    fn alias_hop(&self, node: Node<'s>) -> Option<(Node<'s>, Option<String>)> {
        let definitions = defs(self.scopes, node);
        let definition = definitions
            .first()
            .filter(|definition| definition.kind == DefKind::Variable)?;
        let (id, init) = (definition.node.node("id")?, definition.node.node("init")?);
        if id.is("Identifier") {
            return Some((init, None));
        }
        let key = destructured_name(id, &node.name()?)?;
        Some((init, Some(key)))
    }

    fn hop_of(&self, node: Node<'s>) -> Option<(Node<'s>, Vec<String>)> {
        if node.is("Identifier") {
            return self
                .alias_hop(node)
                .map(|(next, key)| (next, key.into_iter().collect()));
        }
        let property = node
            .node("property")
            .filter(|property| node.is("MemberExpression") && !node.flag("computed") && property.is("Identifier"))?;
        Some((node.node("object")?, vec![property.name()?.into_owned()]))
    }

    fn base_of(&self, node: Node) -> Option<ImportedBinding> {
        if let Some(module) = loaded_module(Some(node)) {
            return Some(ImportedBinding {
                module,
                name: DEFAULT.to_string(),
            });
        }
        if node.is("Identifier") {
            node.name().and_then(|name| self.imports.get(name.as_ref()).cloned())
        } else {
            None
        }
    }

    /// `moduleReference`: the module and the export path an expression reaches.
    pub fn module_reference(&self, expression: Node<'s>) -> Option<ImportedBinding> {
        let mut steps: Vec<(Node<'s>, Vec<String>)> = vec![(unwrapped(expression), Vec::new())];
        let mut index = 0;
        while index < steps.len() {
            let node = steps[index].0;
            index += 1;
            if let Some(base) = self.base_of(node) {
                let head = if base.name == DEFAULT {
                    Vec::new()
                } else {
                    vec![base.name.clone()]
                };
                let parts: Vec<String> = head
                    .into_iter()
                    .chain(steps.iter().rev().flat_map(|(_, parts)| parts.iter().cloned()))
                    .collect();
                let name = if parts.is_empty() {
                    DEFAULT.to_string()
                } else {
                    parts.join(".")
                };
                return Some(ImportedBinding {
                    module: base.module,
                    name,
                });
            }
            let (next, parts) = self.hop_of(node)?;
            if steps.len() >= DEPTHS {
                return None;
            }
            steps.push((unwrapped(next), parts));
        }
        None
    }

    fn factory_logger(&self, call: Node<'s>) -> Option<Logger> {
        let reference = self.module_reference(call.node("callee")?)?;
        let (module, name) = (reference.module.as_str(), reference.name.as_str());
        if module == "pino" && (name == DEFAULT || name == "pino") {
            return Some(Logger {
                library: Library::Pino,
                splat: Splat::Unknown,
            });
        }
        if module == "bunyan" && name == "createLogger" {
            return Some(Logger {
                library: Library::Bunyan,
                splat: Splat::Unknown,
            });
        }
        let first = call.list("arguments").first().copied().flatten();
        (module == "winston" && name == "createLogger").then(|| Logger {
            library: Library::Winston,
            splat: splat_of(self, first),
        })
    }

    /// `initializerOf` of the logger walk: a variable defined once and written once.
    fn single_initializer(&self, node: Node<'s>) -> Option<Node<'s>> {
        let variable = crate::typescript::rules::security_values::variable_of(self.scopes, node)?;
        let definitions = self.scopes.defs(variable);
        let writes = self
            .scopes
            .references(variable)
            .iter()
            .filter(|reference| reference.write)
            .count();
        let [definition] = definitions.as_slice() else {
            return None;
        };
        let plain =
            definition.kind == DefKind::Variable && definition.node.node("id").is_some_and(|id| id.is("Identifier"));
        if plain && writes == 1 {
            definition.node.node("init")
        } else {
            None
        }
    }

    /// `syntacticLogger`: the logger a receiver is followed to in this file.
    pub fn written_logger(&self, receiver: Node<'s>) -> Option<Logger> {
        let mut nodes = vec![unwrapped(receiver)];
        let mut index = 0;
        while index < nodes.len() {
            let node = nodes[index];
            index += 1;
            if node.is("CallExpression")
                && node
                    .node("callee")
                    .and_then(|callee| child_receiver(unwrapped(callee)))
                    .is_none()
            {
                return self.factory_logger(node);
            }
            let next = if node.is("Identifier") {
                self.single_initializer(node)
            } else if node.is("CallExpression") {
                node.node("callee").and_then(|callee| child_receiver(unwrapped(callee)))
            } else {
                None
            };
            let next = next?;
            if nodes.len() >= DEPTHS {
                return None;
            }
            nodes.push(unwrapped(next));
        }
        None
    }
}

/// `declaredLogger`: the logger a receiver's type belongs to.
pub fn declared_logger(scopes: &Scopes, receiver: Node) -> Option<Library> {
    let package = scopes.ask(|types| types.package_among(receiver, &LIBRARIES.map(Library::name)))?;
    LIBRARIES.into_iter().find(|library| library.name() == package)
}

fn child_receiver(callee: Node) -> Option<Node> {
    let property = callee
        .node("property")
        .filter(|property| callee.is("MemberExpression") && !callee.flag("computed") && property.is("Identifier"))?;
    (property.name().as_deref() == Some("child"))
        .then(|| callee.node("object"))
        .flatten()
}
