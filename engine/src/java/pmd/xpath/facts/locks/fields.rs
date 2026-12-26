//! What the fields of a class are, for the lock rules.
use crate::java::pmd::xpath::eval::Machine;
use crate::java::types::model::Type;

/// What a field of the class is, for the lock rules.
#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Scalar,
    /// A `java.util` collection or map: whether the class makes it itself (a final field initialized with
    /// `new java.util...`), and whether that is a `java.util.concurrent` one.
    Collection {
        owned: bool,
        concurrent: bool,
    },
    Other,
}

#[derive(Clone, Copy)]
pub struct Field {
    pub declaration: u32,
    pub is_static: bool,
    pub private: bool,
    pub final_: bool,
    pub volatile: bool,
    pub kind: Kind,
}

impl Field {
    /// A value that never changes.
    pub fn is_constant(&self) -> bool {
        self.final_ && self.kind == Kind::Scalar
    }

    /// Whether a lock of the class can guard all of the field's state.
    pub fn guardable(&self) -> bool {
        self.private && matches!(self.kind, Kind::Scalar | Kind::Collection { owned: true, .. })
    }
}

const SCALARS: &[&str] = &[
    "java.lang.String",
    "java.lang.Boolean",
    "java.lang.Byte",
    "java.lang.Short",
    "java.lang.Character",
    "java.lang.Integer",
    "java.lang.Long",
    "java.lang.Float",
    "java.lang.Double",
];

impl Machine<'_, '_> {
    /// The declaration of the field `name` declared right in `body`.
    pub fn own_field(&self, body: u32, name: &str) -> Option<Field> {
        let named = |declarator: &u32| {
            let ids = self.kids_named(*declarator, "VariableId");
            ids.iter().any(|id| self.text_of(*id, "Name").as_deref() == Some(name))
        };
        self.kids_named(body, "FieldDeclaration")
            .into_iter()
            .find_map(|declaration| {
                let declarators = self.kids_named(declaration, "VariableDeclarator");
                let declarator = declarators.into_iter().find(named)?;
                Some(self.field_facts(declaration, declarator))
            })
    }

    fn field_facts(&self, declaration: u32, declarator: u32) -> Field {
        let final_ = self.has_modifier(declaration, "final");
        Field {
            declaration,
            is_static: self.flag_of(declaration, "Static"),
            private: self.text_of(declaration, "Visibility").as_deref() == Some("private"),
            final_,
            volatile: self.has_modifier(declaration, "volatile"),
            kind: self.field_kind_of(declaration, declarator, final_),
        }
    }

    fn field_kind_of(&self, declaration: u32, declarator: u32, final_: bool) -> Kind {
        let ids = self.kids_named(declarator, "VariableId");
        if ids.iter().any(|id| !self.kids_named(*id, "ArrayDimensions").is_empty()) {
            return Kind::Other;
        }
        let types = ["ClassType", "PrimitiveType", "ArrayType"];
        let mut written = self
            .kids(declaration)
            .iter()
            .filter(|kid| types.contains(&self.name(**kid)));
        match written.next().and_then(|written| self.node_type(*written)) {
            Some(Type::Primitive(_)) => Kind::Scalar,
            Some(Type::Class(name, _)) if SCALARS.contains(&name.as_str()) => Kind::Scalar,
            Some(Type::Class(name, _)) if name.starts_with("java.util.") => self.made_collection(declarator, final_),
            _ => Kind::Other,
        }
    }

    fn made_collection(&self, declarator: u32, owned: bool) -> Kind {
        let calls = self.kids_named(declarator, "ConstructorCall");
        let made = calls.first().and_then(|call| Self::class_name(self.node_type(*call)));
        let collection = |id: &u32| {
            self.node_type_is(*id, "java.util.Collection", false) || self.node_type_is(*id, "java.util.Map", false)
        };
        match made {
            Some(made) if made.starts_with("java.util.") && !blocking(&made) && calls.iter().all(collection) => {
                Kind::Collection {
                    owned,
                    concurrent: made.starts_with("java.util.concurrent."),
                }
            }
            _ => Kind::Other,
        }
    }
}

/// A `java.util.concurrent` queue whose `put` or `take` waits for another thread.
fn blocking(made: &str) -> bool {
    made.starts_with("java.util.concurrent.")
        && ["Blocking", "SynchronousQueue", "DelayQueue", "TransferQueue"]
            .iter()
            .any(|kind| made.contains(kind))
}
