//! The members a class declares, by name and side, with how the class uses them.
use super::Side;
use super::keys::{Key, Name, member_name};
use crate::typescript::rules::support::view::Node;
use std::collections::HashMap;

const DECLARATIONS: [&str; 6] = [
    "MethodDefinition",
    "AccessorProperty",
    "PropertyDefinition",
    "TSAbstractAccessorProperty",
    "TSAbstractMethodDefinition",
    "TSAbstractPropertyDefinition",
];

pub struct Member<'v> {
    declaration: Node<'v>,
    name: Name<'v>,
    read: bool,
    written: bool,
}

/// A name for a tool (`__kind`), or one that only keeps two types of the same shape apart (`#brand`, `_nominal`).
fn is_mark(name: &str) -> bool {
    name.starts_with("__")
        || matches!(
            name.trim_start_matches(['#', '_']).to_ascii_lowercase().as_str(),
            "brand" | "nominal"
        )
}

impl Member<'_> {
    pub fn count(&mut self, only_writes: bool) {
        self.written |= only_writes;
        self.read |= !only_writes;
    }

    fn is_accessor(&self) -> bool {
        match self.declaration.kind() {
            "MethodDefinition" | "TSAbstractMethodDefinition" => {
                matches!(self.declaration.text("kind").as_deref(), Some("get" | "set"))
            }
            kind => matches!(kind, "AccessorProperty" | "TSAbstractAccessorProperty"),
        }
    }

    fn is_private(&self) -> bool {
        matches!(self.name.key, Key::Private(_)) || self.declaration.text("accessibility").as_deref() == Some("private")
    }

    /// A framework reads a decorated member, and only the compiler reads a `declare` field or a mark.
    fn is_for_others(&self) -> bool {
        let decorated = !self.declaration.is("TSParameterProperty") && !self.declaration.nodes("decorators").is_empty();
        decorated || self.declaration.flag("declare") || is_mark(&self.name.text)
    }

    fn is_used(&self) -> bool {
        self.is_for_others() || self.read || (self.written && self.is_accessor())
    }
}

#[derive(Default)]
pub struct Members<'v> {
    instance: HashMap<Key, Member<'v>>,
    shared: HashMap<Key, Member<'v>>,
}

/// The constructor's parameter that is a property, with the identifier that names it.
fn parameter_name(parameter: Node) -> Option<Name> {
    let named = parameter.node("parameter")?;
    member_name(
        if named.is("Identifier") {
            named
        } else {
            named.node("left")?
        },
        false,
    )
}

impl<'v> Members<'v> {
    pub fn of(class: Node<'v>) -> Members<'v> {
        let mut members = Members::default();
        for declaration in class.node("body").map(|body| body.nodes("body")).unwrap_or_default() {
            if declaration.is("MethodDefinition") && declaration.text("kind").as_deref() == Some("constructor") {
                let parameters = declaration
                    .node("value")
                    .map(|value| value.nodes("params"))
                    .unwrap_or_default();
                for parameter in parameters
                    .into_iter()
                    .filter(|parameter| parameter.is("TSParameterProperty"))
                {
                    members.declare(parameter, parameter_name(parameter));
                }
            } else if DECLARATIONS.contains(&declaration.kind()) {
                let name = declaration
                    .node("key")
                    .and_then(|key| member_name(key, declaration.flag("computed")));
                members.declare(declaration, name);
            }
        }
        members
    }

    /// A later member of the same name stands for the earlier one: of a getter and its setter the last one written.
    fn declare(&mut self, declaration: Node<'v>, name: Option<Name<'v>>) {
        let Some(name) = name else { return };
        let side = if declaration.flag("static") {
            Side::Static
        } else {
            Side::Instance
        };
        self.on(side).insert(
            name.key.clone(),
            Member {
                declaration,
                name,
                read: false,
                written: false,
            },
        );
    }

    pub fn on(&mut self, side: Side) -> &mut HashMap<Key, Member<'v>> {
        match side {
            Side::Instance => &mut self.instance,
            Side::Static => &mut self.shared,
        }
    }

    /// A use of the name by an object whose side is not known.
    pub fn count(&mut self, key: &Key, only_writes: bool) {
        for members in [&mut self.instance, &mut self.shared] {
            if let Some(member) = members.get_mut(key) {
                member.count(only_writes);
            }
        }
    }

    pub fn read_all(&mut self) {
        self.instance
            .values_mut()
            .chain(self.shared.values_mut())
            .for_each(|member| member.count(false));
    }

    pub fn unused(&self) -> impl Iterator<Item = &Name<'v>> {
        self.instance
            .values()
            .chain(self.shared.values())
            .filter(|member| member.is_private() && !member.is_used())
            .map(|member| &member.name)
    }
}
