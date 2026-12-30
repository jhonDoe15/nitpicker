//! The Java syntax tree in the shape javac's `com.sun.source.tree` gives it, built from the tree-sitter tree: the
//! design facts are defined by what `javac` parses (two declarators are two variables, a record has its component
//! fields, an enum constant is a variable initialised with `new`), so they are read from this shape.
mod literal;
mod lower_decl;
mod lower_expr;
mod lower_stmt;
pub(super) mod text;

pub(super) use lower_decl::lower_unit;
use crate::engine::source::SourceFile;
use tree_sitter::Node;

pub(super) type Id = u32;

pub(super) const PUBLIC: u8 = 1;
pub(super) const PRIVATE: u8 = 2;
pub(super) const PROTECTED: u8 = 4;
pub(super) const STATIC: u8 = 8;
pub(super) const FINAL: u8 = 16;
pub(super) const SYNCHRONIZED: u8 = 32;

#[derive(Default)]
pub(super) struct Mods {
    pub flags: u8,
    pub annotations: Vec<Id>,
}

impl Mods {
    pub(super) fn has(&self, flag: u8) -> bool {
        self.flags & flag != 0
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Flavor {
    Class,
    Interface,
    Enum,
    Record,
    Annotation,
}

pub(super) struct Class {
    pub flavor: Flavor,
    pub name: String,
    pub mods: Mods,
    pub type_params: Vec<String>,
    pub bounds: Vec<Id>,
    pub extends: Option<Id>,
    pub implements: Vec<Id>,
    pub members: Vec<Id>,
}

pub(super) struct Method {
    /// `<init>` for a constructor.
    pub name: String,
    pub mods: Mods,
    pub type_params: Vec<String>,
    /// The return type, the type parameter bounds and the `throws` list, for the scanners that visit every name.
    pub bounds: Vec<Id>,
    pub returns: Option<Id>,
    pub params: Vec<Id>,
    pub body: Option<Id>,
}

pub(super) struct Variable {
    pub name: String,
    pub mods: Mods,
    /// Absent for an implicit lambda parameter.
    pub ty: Option<Id>,
    pub init: Option<Id>,
    pub varargs: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Operator {
    Or,
    And,
    Equal,
    NotEqual,
    Other,
}

pub(super) enum Literal {
    Text(String),
    /// As `String.valueOf` writes the value.
    Number(String),
    Character(String),
    Boolean,
    Null,
}

pub(super) enum Kind {
    Class(Box<Class>),
    Method(Box<Method>),
    Variable(Box<Variable>),
    Annotation(Id, Vec<Id>),
    Block(Vec<Id>),
    Empty,
    Statement(Id),
    Return(Option<Id>),
    Throw(Id),
    Yield(Id),
    Break,
    If(Id, Id, Option<Id>),
    Switch(Id, Vec<Id>),
    /// `rule` marks an arrow case, which has a body; a colon case has statements.
    Case { rule: bool, labels: Vec<Id>, guard: Option<Id>, body: Vec<Id> },
    DefaultLabel,
    ConstantLabel(Id),
    PatternLabel(Id),
    For { init: Vec<Id>, condition: Option<Id>, update: Vec<Id>, body: Id },
    ForEach(Id, Id, Id),
    While(Id, Id),
    DoWhile(Id, Id),
    Try { resources: Vec<Id>, block: Id, catches: Vec<Id>, finally: Option<Id> },
    Catch(Id, Id),
    /// `synchronized`, `assert`, a labeled statement or anything else that only holds other nodes.
    Other(Vec<Id>),
    Identifier(String),
    Select(Id, String),
    Literal(Literal),
    Parens(Id),
    Binary(Operator, Id, Id),
    /// An increment or decrement when `step`; `minus` for `-x`.
    Unary { step: bool, minus: bool, operand: Id },
    Assign(Id, Id),
    Compound(Id, Id),
    Conditional(Id, Id, Id),
    InstanceOf(Id, Id),
    Cast(Id, Id),
    /// `at` and `line` are where the called name is written.
    Invoke { select: Id, arguments: Vec<Id>, at: usize, line: usize },
    NewClass { enclosing: Option<Id>, ty: Id, arguments: Vec<Id>, body: Option<Id> },
    NewArray(Vec<Id>),
    ArrayAccess(Id, Id),
    Lambda(Vec<Id>, Id),
    MemberReference { qualifier: Id, name: String, constructor: bool },
    BindingPattern(Id),
    RecordPattern(Id, Vec<Id>),
    Primitive(String),
    ArrayType(Id),
    Parameterized(Id, Vec<Id>),
    Wildcard(Option<(bool, Id)>),
    Annotated(Id),
}

pub(super) struct J<'t> {
    pub kind: Kind,
    pub unit: usize,
    pub node: Node<'t>,
    pub start: usize,
    pub end: usize,
    pub line: usize,
}

pub(super) struct Ast<'t> {
    pub sources: &'t [SourceFile],
    pub nodes: Vec<J<'t>>,
}

impl<'t> Ast<'t> {
    pub(super) fn new(sources: &'t [SourceFile]) -> Ast<'t> {
        Ast { sources, nodes: Vec::new() }
    }

    pub(super) fn at(&self, id: Id) -> &J<'t> {
        &self.nodes[id as usize]
    }

    pub(super) fn kind(&self, id: Id) -> &Kind {
        &self.nodes[id as usize].kind
    }

    pub(super) fn class(&self, id: Id) -> &Class {
        match self.kind(id) {
            Kind::Class(class) => class,
            _ => unreachable!("a class"),
        }
    }

    pub(super) fn method(&self, id: Id) -> &Method {
        match self.kind(id) {
            Kind::Method(method) => method,
            _ => unreachable!("a method"),
        }
    }

    pub(super) fn variable(&self, id: Id) -> &Variable {
        match self.kind(id) {
            Kind::Variable(variable) => variable,
            _ => unreachable!("a variable"),
        }
    }

    pub(super) fn unparen(&self, mut id: Id) -> Id {
        while let Kind::Parens(inner) = self.kind(id) {
            id = *inner;
        }
        id
    }

    /// `Names.unwrap`: without parentheses and casts.
    pub(super) fn unwrap(&self, id: Id) -> Id {
        let mut current = self.unparen(id);
        while let Kind::Cast(_, operand) = self.kind(current) {
            current = self.unparen(*operand);
        }
        current
    }

    /// Calls `visit` on each child of a node, in the order javac's `TreeScanner` visits them.
    pub(super) fn children(&self, id: Id, visit: &mut dyn FnMut(Id)) {
        let mut each = |ids: &[Id]| ids.iter().for_each(|id| visit(*id));
        match self.kind(id) {
            Kind::Class(class) => {
                each(&class.mods.annotations);
                each(&class.bounds);
                each(class.extends.as_slice());
                each(&class.implements);
                each(&class.members);
            }
            Kind::Method(method) => {
                each(&method.mods.annotations);
                each(&method.bounds);
                each(&method.params);
                each(method.body.as_slice());
            }
            Kind::Variable(variable) => {
                each(&variable.mods.annotations);
                each(variable.ty.as_slice());
                each(variable.init.as_slice());
            }
            Kind::Annotation(name, arguments) => {
                each(&[*name]);
                each(arguments);
            }
            Kind::Block(all) | Kind::Other(all) | Kind::NewArray(all) => each(all),
            Kind::Empty | Kind::Break | Kind::DefaultLabel | Kind::Identifier(_) | Kind::Literal(_) => {}
            Kind::Primitive(_) | Kind::Wildcard(None) => {}
            Kind::Statement(one) | Kind::Throw(one) | Kind::Yield(one) | Kind::Parens(one) => each(&[*one]),
            Kind::ConstantLabel(one) | Kind::PatternLabel(one) | Kind::Select(one, _) => each(&[*one]),
            Kind::BindingPattern(one) | Kind::ArrayType(one) | Kind::Annotated(one) => each(&[*one]),
            Kind::Unary { operand, .. } => each(&[*operand]),
            Kind::Wildcard(Some((_, bound))) => each(&[*bound]),
            Kind::MemberReference { qualifier, .. } => each(&[*qualifier]),
            Kind::Return(value) => each(value.as_slice()),
            Kind::If(condition, then, otherwise) => {
                each(&[*condition, *then]);
                each(otherwise.as_slice());
            }
            Kind::Switch(selector, cases) => {
                each(&[*selector]);
                each(cases);
            }
            Kind::Case { labels, guard, body, .. } => {
                each(labels);
                each(guard.as_slice());
                each(body);
            }
            Kind::For { init, condition, update, body } => {
                each(init);
                each(condition.as_slice());
                each(update);
                each(&[*body]);
            }
            Kind::ForEach(a, b, c) | Kind::Conditional(a, b, c) => each(&[*a, *b, *c]),
            Kind::While(a, b) | Kind::DoWhile(a, b) | Kind::Catch(a, b) | Kind::Binary(_, a, b) => each(&[*a, *b]),
            Kind::Assign(a, b) | Kind::Compound(a, b) | Kind::InstanceOf(a, b) => each(&[*a, *b]),
            Kind::Cast(a, b) | Kind::ArrayAccess(a, b) => each(&[*a, *b]),
            Kind::Try { resources, block, catches, finally } => {
                each(resources);
                each(&[*block]);
                each(catches);
                each(finally.as_slice());
            }
            Kind::Invoke { select, arguments, .. } => {
                each(&[*select]);
                each(arguments);
            }
            Kind::NewClass { enclosing, ty, arguments, body } => {
                each(enclosing.as_slice());
                each(&[*ty]);
                each(arguments);
                each(body.as_slice());
            }
            Kind::Lambda(params, body) => {
                each(params);
                each(&[*body]);
            }
            Kind::Parameterized(base, arguments) => {
                each(&[*base]);
                each(arguments);
            }
            Kind::RecordPattern(ty, nested) => {
                each(&[*ty]);
                each(nested);
            }
        }
    }

    pub(super) fn child_list(&self, id: Id) -> Vec<Id> {
        let mut found = Vec::new();
        self.children(id, &mut |child| found.push(child));
        found
    }
}
