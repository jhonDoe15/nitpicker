#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    Single,
    List,
    Object,
}

pub struct Property {
    pub name: String,
    pub written: String,
    pub aliases: Vec<String>,
}

pub struct Type {
    pub name: String,
    pub line: usize,
    pub properties: Vec<Property>,
    pub enumeration: bool,
    pub custom: bool,
    pub ignores_unknown: bool,
    pub text: String,
}

pub struct Root {
    pub entity: String,
    pub field: String,
    pub column: String,
    pub written: String,
    pub converter: Option<String>,
    pub native: bool,
}

pub struct Converter {
    pub name: String,
    pub value: String,
    pub applies: bool,
}

#[derive(Default)]
pub struct File {
    pub path: String,
    pub package: String,
    pub imports: Vec<String>,
    pub types: Vec<Type>,
    pub roots: Vec<Root>,
    pub converters: Vec<Converter>,
}
