//! `model/`: what the program knows of a file, a type and its members.
mod read;

pub(super) use read::{read_type, read_unit};
use super::ast::{Ast, Flavor, Id};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};

/// A method of a type: the type's index and the method's place in it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) struct MethodRef {
    pub owner: usize,
    pub at: usize,
}

/// A field of a type.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct FieldRef {
    pub owner: usize,
    pub at: usize,
}

/// A file's package and imports.
#[derive(Default)]
pub(super) struct Unit {
    pub file: String,
    pub pkg: String,
    pub single: HashMap<String, String>,
    pub on_demand: Vec<String>,
    pub static_single: Vec<String>,
    pub static_on_demand: Vec<String>,
    pub lombok: bool,
}

pub(super) struct Field {
    pub name: String,
    pub node: Id,
    pub is_static: bool,
}

pub(super) struct Method {
    /// The declaration; a getter that Lombok or a record adds has none.
    pub tree: Option<Id>,
    pub name: String,
    pub params: Vec<Param>,
    pub returns: Option<Id>,
    pub flags: u8,
    pub line: usize,
    pub type_vars: HashSet<String>,
    pub id: String,
    pub accessor_field: Option<String>,
}

#[derive(Clone)]
pub(super) struct Param {
    pub name: String,
    pub ty: Option<Id>,
    pub varargs: bool,
}

impl Method {
    pub(super) fn is_constructor(&self) -> bool {
        self.name == "<init>"
    }

    pub(super) fn is_static(&self) -> bool {
        self.flags & super::ast::STATIC != 0
    }

    pub(super) fn body(&self, ast: &Ast) -> Option<Id> {
        self.tree.and_then(|tree| ast.method(tree).body)
    }

    pub(super) fn returns_void(&self, ast: &Ast) -> bool {
        self.returns.is_some_and(|ty| super::ast::text::source_text(ast, ty) == "void")
    }

    pub(super) fn is_varargs(&self) -> bool {
        self.params.last().is_some_and(|param| param.varargs)
    }

    pub(super) fn fixed_count(&self) -> usize {
        self.params.len() - usize::from(self.is_varargs())
    }

    pub(super) fn accepts(&self, count: usize) -> bool {
        self.params.len() == count || (self.is_varargs() && count + 1 >= self.params.len())
    }

    pub(super) fn is_equals(&self) -> bool {
        self.name == "equals" && !self.is_static() && self.params.len() == 1
    }
}

/// The class-level Lombok switches.
#[derive(Default, Clone, Copy)]
pub(super) struct Lombok {
    pub data: bool,
    pub private_fields: bool,
    pub final_fields: bool,
    pub replaceable: bool,
}

pub(super) struct TypeInfo {
    pub unit: usize,
    pub tree: Id,
    pub flavor: Flavor,
    pub outer: Option<usize>,
    pub simple: String,
    pub qualified: String,
    pub fqn: String,
    pub id: String,
    pub type_vars: HashSet<String>,
    pub nested: HashMap<String, usize>,
    pub fields: Vec<Field>,
    pub cases: Vec<String>,
    pub methods: Vec<Method>,
    pub lombok: Lombok,
    pub design_kind: &'static str,
    /// The supertypes that are in the sources, filled when first asked for.
    pub linked: Cell<bool>,
    pub supers: RefCell<Vec<usize>>,
    pub superclass: Cell<Option<usize>>,
    /// Whether a supertype is outside the sources.
    pub leaves_sources: Cell<bool>,
}

impl TypeInfo {
    pub(super) fn is_interface(&self) -> bool {
        matches!(self.flavor, Flavor::Interface | Flavor::Annotation)
    }

    pub(super) fn is_shaped(&self) -> bool {
        matches!(self.design_kind, "class" | "data")
    }

    pub(super) fn is_asked(&self) -> bool {
        self.is_shaped() || self.design_kind == "interface"
    }

    pub(super) fn field(&self, name: &str) -> Option<usize> {
        self.fields.iter().position(|field| field.name == name)
    }
}

/// `model/Ty.java`: a type of the sources, the text of another type, or nothing known.
#[derive(Clone, PartialEq)]
pub(super) enum Ty {
    Unknown,
    Project(usize),
    Text(String),
}

impl Ty {
    pub(super) fn project(&self) -> Option<usize> {
        match self {
            Ty::Project(index) => Some(*index),
            _ => None,
        }
    }

    /// The last segment of the text of a type outside the sources, or of the simple name of one inside.
    pub(super) fn raw<'a>(&'a self, types: &'a [TypeInfo]) -> &'a str {
        let text = match self {
            Ty::Unknown => "",
            Ty::Project(index) => &types[*index].simple,
            Ty::Text(text) => text,
        };
        text.rsplit('.').next().unwrap_or("")
    }

    pub(super) fn is_array(&self) -> bool {
        matches!(self, Ty::Text(text) if text.ends_with("[]"))
    }

    pub(super) fn render(&self, types: &[TypeInfo]) -> Option<String> {
        match self {
            Ty::Unknown => None,
            Ty::Project(index) => Some(types[*index].id.clone()),
            Ty::Text(text) => Some(text.clone()),
        }
    }
}
