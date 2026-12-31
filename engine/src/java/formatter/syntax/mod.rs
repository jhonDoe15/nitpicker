//! A syntax tree with the shapes the formatter's rules are written for. Reads what the original reads on JDK 21 and
//! later.
mod parser;
mod strict;
mod walk;

pub use parser::{is_primitive, is_reserved, precedence};
pub use walk::flattened;

use super::input::Input;

/// The tree of a whole file; nothing when it is not Java that this parser reads.
pub fn parse<'t>(input: &Input<'t>) -> Option<Node<'t>> {
    parser::parse(input).filter(strict::is_valid)
}

#[derive(Clone, Debug)]
pub struct Node<'t> {
    pub start: usize,
    pub end: usize,
    pub kind: NodeKind<'t>,
}

pub type Child<'t> = Box<Node<'t>>;

#[derive(Clone, Debug, Default)]
pub struct Modifiers<'t> {
    pub annotations: Vec<Node<'t>>,
}

/// A name with an optional type and value: a field, local, parameter, resource or pattern variable.
#[derive(Clone, Debug)]
pub struct Variable<'t> {
    pub modifiers: Modifiers<'t>,
    pub of_type: Option<Child<'t>>,
    /// Empty for `_`.
    pub name: &'t str,
    /// `Outer.this` for a receiver parameter.
    pub receiver: Option<Child<'t>>,
    pub value: Option<Child<'t>>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TypeKind {
    Class,
    Interface,
    Enum,
    Record,
    Annotation,
    /// The class around the methods of a file that declares none.
    Implicit,
}

#[derive(Clone, Debug)]
pub struct TypeDeclaration<'t> {
    pub kind: TypeKind,
    pub modifiers: Modifiers<'t>,
    pub name: &'t str,
    pub parameters: Vec<Node<'t>>,
    pub components: Vec<Node<'t>>,
    pub superclass: Option<Child<'t>>,
    pub interfaces: Vec<Node<'t>>,
    pub permits: Vec<Node<'t>>,
    pub constants: Vec<Constant<'t>>,
    pub members: Vec<Node<'t>>,
}

#[derive(Clone, Debug)]
pub struct Constant<'t> {
    pub start: usize,
    pub annotations: Vec<Node<'t>>,
    pub name: &'t str,
    pub arguments: Vec<Node<'t>>,
    pub body: Option<Vec<Node<'t>>>,
}

#[derive(Clone, Debug)]
pub struct Method<'t> {
    pub modifiers: Modifiers<'t>,
    pub type_parameters: Vec<Node<'t>>,
    /// Nothing for a constructor.
    pub returns: Option<Child<'t>>,
    pub name: &'t str,
    pub is_compact: bool,
    pub receiver: Option<Child<'t>>,
    pub parameters: Vec<Node<'t>>,
    pub throws: Vec<Node<'t>>,
    pub default: Option<Child<'t>>,
    pub body: Option<Vec<Node<'t>>>,
}

#[derive(Clone, Debug)]
pub struct Case<'t> {
    /// Nothing for `default`.
    pub labels: Vec<Node<'t>>,
    pub guard: Option<Child<'t>>,
    pub is_rule: bool,
    /// The statements, or the one body of a rule.
    pub body: Vec<Node<'t>>,
}

#[derive(Clone, Debug)]
pub struct Catch<'t> {
    pub parameter: Node<'t>,
    pub body: Child<'t>,
}

#[derive(Clone, Debug)]
pub struct Directive<'t> {
    pub word: &'t str,
    pub name: Child<'t>,
    pub separator: &'t str,
    pub items: Vec<Node<'t>>,
}

#[derive(Clone, Debug)]
pub enum NodeKind<'t> {
    Identifier(&'t str),
    Literal,
    Select(Child<'t>, &'t str),
    Call {
        on: Option<Child<'t>>,
        types: Vec<Node<'t>>,
        name: &'t str,
        arguments: Vec<Node<'t>>,
    },
    Index(Child<'t>, Child<'t>),
    New {
        outer: Option<Child<'t>>,
        types: Vec<Node<'t>>,
        annotations: Vec<Node<'t>>,
        of_type: Child<'t>,
        arguments: Vec<Node<'t>>,
        body: Option<Vec<Node<'t>>>,
    },
    NewArray {
        of_type: Option<Child<'t>>,
        annotations: Vec<Vec<Node<'t>>>,
        sizes: Vec<Node<'t>>,
        values: Option<Vec<Node<'t>>>,
    },
    Lambda {
        parameters: Vec<Node<'t>>,
        body: Child<'t>,
    },
    Reference {
        on: Child<'t>,
        types: Vec<Node<'t>>,
        name: &'t str,
    },
    Unary(&'static str, Child<'t>),
    Postfix(&'static str, Child<'t>),
    Binary(&'static str, Child<'t>, Child<'t>),
    Assign(&'static str, Child<'t>, Child<'t>),
    Conditional(Child<'t>, Child<'t>, Child<'t>),
    InstanceOf(Child<'t>, Child<'t>),
    Cast(Child<'t>, Child<'t>),
    Parenthesized(Child<'t>),
    Switch(Child<'t>, Vec<Case<'t>>),
    Annotation(Child<'t>, Vec<Node<'t>>),
    AnyPattern,
    Binding(Variable<'t>),
    RecordPattern(Child<'t>, Vec<Node<'t>>),
    DefaultLabel,

    Primitive(&'t str),
    Array(Child<'t>),
    Annotated(Vec<Node<'t>>, Child<'t>),
    Generic(Child<'t>, Vec<Node<'t>>),
    Wildcard(Option<(&'static str, Child<'t>)>),
    Intersection(Vec<Node<'t>>),
    Union(Vec<Node<'t>>),
    TypeParameter {
        annotations: Vec<Node<'t>>,
        name: &'t str,
        bounds: Vec<Node<'t>>,
    },

    Block {
        is_static: bool,
        statements: Vec<Node<'t>>,
    },
    Empty,
    Expression(Child<'t>),
    Return(Option<Child<'t>>),
    Throw(Child<'t>),
    Yield(Child<'t>),
    Jump(&'static str, Option<&'t str>),
    Assert(Child<'t>, Option<Child<'t>>),
    Labeled(&'t str, Child<'t>),
    If(Child<'t>, Child<'t>, Option<Child<'t>>),
    While(Child<'t>, Child<'t>),
    Do(Child<'t>, Child<'t>),
    For {
        init: Vec<Node<'t>>,
        condition: Option<Child<'t>>,
        update: Vec<Node<'t>>,
        body: Child<'t>,
    },
    ForEach(Child<'t>, Child<'t>, Child<'t>),
    Synchronized(Child<'t>, Child<'t>),
    Try {
        resources: Vec<Node<'t>>,
        body: Child<'t>,
        catches: Vec<Catch<'t>>,
        finally: Option<Child<'t>>,
    },

    Variable(Variable<'t>),
    Method(Method<'t>),
    Type(TypeDeclaration<'t>),
    Package(Vec<Node<'t>>, Child<'t>),
    Import(Child<'t>),
    Module {
        annotations: Vec<Node<'t>>,
        name: Child<'t>,
        directives: Vec<Directive<'t>>,
    },
    File {
        package: Option<Child<'t>>,
        imports: Vec<Node<'t>>,
        types: Vec<Node<'t>>,
        module: Option<Child<'t>>,
    },
}
