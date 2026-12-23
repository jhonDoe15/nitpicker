pub mod calls;
pub mod command;
pub mod concepts;
pub mod depth;
pub mod state;

use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Visibility {
    Exported,
    Module,
    Hidden,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum TypeKind {
    Class,
    Interface,
    Enum,
    Record,
    Annotation,
    Module,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum MemberKind {
    Method,
    Constructor,
    Field,
    Initializer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Shape {
    Body,
    Accessor,
    PassThrough,
    Factory,
    Constant,
}

#[derive(Clone, Debug, Serialize)]
pub struct Member {
    pub name: String,
    pub kind: MemberKind,
    pub line: usize,
    pub visibility: Visibility,
    pub parameters: u32,
    pub statements: u32,
    #[serde(rename = "abstract")]
    pub is_abstract: bool,
    pub overrides: bool,
    pub entry: bool,
    pub shape: Shape,
}

#[derive(Clone, Debug, Serialize)]
pub struct Type {
    pub name: String,
    pub kind: TypeKind,
    pub line: usize,
    pub visibility: Visibility,
    pub data: bool,
    pub supertypes: Vec<String>,
    pub members: Vec<Member>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct FileUnits {
    pub file: String,
    pub package: String,
    pub types: Vec<Type>,
}
