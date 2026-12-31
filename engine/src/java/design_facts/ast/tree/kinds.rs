pub(in crate::java::design_facts) type Id = u32;

pub(in crate::java::design_facts) const PUBLIC: u8 = 1;
pub(in crate::java::design_facts) const PRIVATE: u8 = 2;
pub(in crate::java::design_facts) const PROTECTED: u8 = 4;
pub(in crate::java::design_facts) const STATIC: u8 = 8;
pub(in crate::java::design_facts) const FINAL: u8 = 16;
pub(in crate::java::design_facts) const SYNCHRONIZED: u8 = 32;

#[derive(Default)]
pub(in crate::java::design_facts) struct Mods {
    pub flags: u8,
    pub annotations: Vec<Id>,
}

impl Mods {
    pub(in crate::java::design_facts) fn has(&self, flag: u8) -> bool {
        self.flags & flag != 0
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(in crate::java::design_facts) enum Flavor {
    Class,
    Interface,
    Enum,
    Record,
    Annotation,
}

pub(in crate::java::design_facts) struct Class {
    pub flavor: Flavor,
    pub name: String,
    pub mods: Mods,
    pub type_params: Vec<String>,
    pub bounds: Vec<Id>,
    pub extends: Option<Id>,
    pub implements: Vec<Id>,
    pub members: Vec<Id>,
}

pub(in crate::java::design_facts) struct Method {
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

pub(in crate::java::design_facts) struct Variable {
    pub name: String,
    pub mods: Mods,
    /// Absent for an implicit lambda parameter.
    pub ty: Option<Id>,
    pub init: Option<Id>,
    pub varargs: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub(in crate::java::design_facts) enum Operator {
    Or,
    And,
    Equal,
    NotEqual,
    Other,
}

pub(in crate::java::design_facts) enum Literal {
    Text(String),
    /// As `String.valueOf` writes the value.
    Number(String),
    Character(String),
    Boolean,
    Null,
}

pub(in crate::java::design_facts) enum Kind {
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
    Case {
        rule: bool,
        labels: Vec<Id>,
        guard: Option<Id>,
        body: Vec<Id>,
    },
    DefaultLabel,
    ConstantLabel(Id),
    PatternLabel(Id),
    For {
        init: Vec<Id>,
        condition: Option<Id>,
        update: Vec<Id>,
        body: Id,
    },
    ForEach(Id, Id, Id),
    While(Id, Id),
    DoWhile(Id, Id),
    Try {
        resources: Vec<Id>,
        block: Id,
        catches: Vec<Id>,
        finally: Option<Id>,
    },
    Catch(Id, Id),
    /// `synchronized`, `assert`, a labeled statement or anything else that only holds other nodes.
    Other(Vec<Id>),
    Identifier(String),
    Select(Id, String),
    Literal(Literal),
    Parens(Id),
    Binary(Operator, Id, Id),
    /// An increment or decrement when `step`; `minus` for `-x`.
    Unary {
        step: bool,
        minus: bool,
        operand: Id,
    },
    Assign(Id, Id),
    Compound(Id, Id),
    Conditional(Id, Id, Id),
    InstanceOf(Id, Id),
    Cast(Id, Id),
    /// `at` and `line` are where the called name is written.
    Invoke {
        select: Id,
        arguments: Vec<Id>,
        at: usize,
        line: usize,
    },
    NewClass {
        enclosing: Option<Id>,
        ty: Id,
        arguments: Vec<Id>,
        body: Option<Id>,
    },
    NewArray(Vec<Id>),
    ArrayAccess(Id, Id),
    Lambda(Vec<Id>, Id),
    MemberReference {
        qualifier: Id,
        name: String,
        constructor: bool,
    },
    BindingPattern(Id),
    RecordPattern(Id, Vec<Id>),
    Primitive(String),
    ArrayType(Id),
    Parameterized(Id, Vec<Id>),
    Wildcard(Option<(bool, Id)>),
    Annotated(Id),
}
