//! The members of the run's own classes as javac wrote them into the build's class files: access bits, the methods
//! Lombok wrote (`@lombok.Generated`), their first lines and the fields their code loads and stores. Read only for
//! runs over code compiled with Lombok, from the class directories the build gives (`Options::classes`).
use super::classfile::ParameterNames;
use rayon::prelude::*;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

mod annotations;
mod code;
mod parse;
mod pool;
mod signatures;

pub(super) use code::width;
pub use parse::parse;

pub const ACC_PUBLIC: u16 = 0x0001;
pub const ACC_PRIVATE: u16 = 0x0002;
pub const ACC_PROTECTED: u16 = 0x0004;
pub const ACC_STATIC: u16 = 0x0008;
pub const ACC_FINAL: u16 = 0x0010;
pub const ACC_SYNCHRONIZED: u16 = 0x0020;
pub const ACC_NATIVE: u16 = 0x0100;

/// A load or store of a field in a method's code.
#[derive(Clone, Debug)]
pub struct Access {
    /// The class the instruction names, a binary name with dots: `p.Outer$Inner`.
    pub owner: String,
    pub name: String,
    pub store: bool,
    pub is_static: bool,
    pub line: usize,
}

/// A call in a method's code: the class the instruction names, the method's name and descriptor, and the line of
/// its instruction (0 until the code is read).
#[derive(Clone, Debug)]
pub struct Call {
    pub is_static: bool,
    pub owner: String,
    pub name: String,
    pub descriptor: String,
    pub line: usize,
}

#[derive(Clone, Debug, Default)]
pub struct CompiledMethod {
    pub name: String,
    pub descriptor: String,
    pub access: u16,
    /// Lombok wrote it: it carries `@lombok.Generated`.
    pub generated: bool,
    /// The lowest line of its line table.
    pub line: Option<usize>,
    /// The line of its first instruction.
    pub entry_line: Option<usize>,
    pub accesses: Vec<Access>,
    pub calls: Vec<Call>,
    /// The methods its lambdas and method references name; javac moves a lambda's body into a method of the class.
    pub handles: Vec<Call>,
    /// Its code has an `invokedynamic`, `athrow` or `monitorenter`: SpotBugs takes it as having side effects.
    pub opaque: bool,
    /// Its code loads local 0, which is `this` in an instance method.
    pub loads_this: bool,
    /// The annotations javac kept on it (class and runtime retention), by name with dots.
    pub annotations: Vec<String>,
    /// The same annotations with their element values.
    pub annotation_values: Vec<Annotation>,
    /// One entry per `RuntimeVisibleParameterAnnotations` or `RuntimeInvisibleParameterAnnotations` attribute: the
    /// annotations of each parameter the attribute lists (javac may list fewer than the descriptor has).
    pub parameter_attributes: Vec<Vec<Vec<Annotation>>>,
    /// The names of the type annotations it carries (return, parameter, `throws` and type-argument positions).
    pub type_annotations: Vec<String>,
    /// Its `throws` clause as the `Exceptions` attribute lists it, by binary name with dots.
    pub exceptions: Vec<String>,
    /// Its `Signature` attribute: the generic form of its descriptor.
    pub signature: Option<String>,
}

#[derive(Clone, Debug)]
pub struct CompiledField {
    pub name: String,
    pub descriptor: String,
    pub access: u16,
    /// javac wrote a `ConstantValue` for it: a final field set to a compile-time constant.
    pub constant: bool,
    /// The value of that `ConstantValue`: integers of every width as `Int`, floats and doubles as `Float`.
    pub value: Option<Value>,
    /// Lombok wrote it: it carries `@lombok.Generated`.
    pub generated: bool,
    /// The annotations javac kept on it (class and runtime retention), by name with dots.
    pub annotations: Vec<String>,
    /// The same annotations with their element values.
    pub annotation_values: Vec<Annotation>,
    /// The names of the type annotations it carries.
    pub type_annotations: Vec<String>,
    /// Its `Signature` attribute: the generic form of its descriptor.
    pub signature: Option<String>,
}

/// One annotation of a class file: its name with dots (`p.Outer$Inner`) and the element values it lists.
#[derive(Clone, Debug, PartialEq)]
pub struct Annotation {
    pub name: String,
    pub elements: Vec<(String, Value)>,
}

/// An element value or a constant (JVMS 4.7.16.1). Integers of every width, `char` and `boolean` read as `Int`
/// through a constant and as `Boolean` through an element; a float is widened to a double.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Boolean(bool),
    Int(i64),
    Float(f64),
    Text(String),
    /// The enum's binary name with dots and the constant's name.
    Enum(String, String),
    /// The class literal's type as source writes it: `java.lang.String`, `int`, `int[]`.
    Class(String),
    Annotation(Box<Annotation>),
    Array(Vec<Value>),
}

#[derive(Clone, Debug, Default)]
pub struct CompiledClass {
    pub access: u16,
    /// Lombok wrote the whole class (a builder): it carries `@lombok.Generated`.
    pub generated: bool,
    /// For a member class: the access bits its `InnerClasses` entry gives, `static` among them.
    pub nested: Option<u16>,
    /// The member classes it declares, by binary name with dots.
    pub members: Vec<String>,
    /// Its superclass and interfaces, by binary name with dots.
    pub superclass: Option<String>,
    pub interfaces: Vec<String>,
    /// The annotations javac kept on it (class and runtime retention), by name with dots.
    pub annotations: Vec<String>,
    /// The same annotations with their element values.
    pub annotation_values: Vec<Annotation>,
    /// The names of the type annotations on its supertypes and type parameters.
    pub type_annotations: Vec<String>,
    /// The class around it: its `InnerClasses` entry's outer class, else its `EnclosingMethod`'s class
    /// (a local or anonymous class). ArchUnit's `getEnclosingClass`.
    pub outer: Option<String>,
    /// The `SourceFile` attribute.
    pub source_file: Option<String>,
    /// The `Signature` attribute: type parameters and generic supertypes.
    pub signature: Option<String>,
    /// The `k` of `@kotlin.Metadata`: 1 class, 2 file facade, 3 synthetic class, 4 multi-file facade, 5 part.
    pub kotlin_kind: Option<i32>,
    /// The classes it depends on as ArchUnit's `getDirectDependenciesFromSelf` lists them, by binary name with dots:
    /// its supertypes, the types in its member descriptors and signatures, `throws`, annotations (their class,
    /// class and enum values), and in code the owners of field and method references, `new` and `instanceof`
    /// operands, class constants, method-handle owners and catch types. An array of a class is listed as
    /// `[Lpkg.Name;` in every dimension and as the class. A cast or an array creation is not a dependency.
    /// It includes the class itself where its code names it.
    pub references: BTreeSet<String>,
    /// The class as the type index reads class files.
    pub info: Option<super::model::ClassInfo>,
    pub fields: Vec<CompiledField>,
    /// In class-file order.
    pub methods: Vec<CompiledMethod>,
}

impl CompiledClass {
    pub fn field(&self, name: &str) -> Option<&CompiledField> {
        self.fields.iter().find(|field| field.name == name)
    }
    /// The lowest line any method has code on: where SpotBugs places findings about the whole class.
    pub fn first_line(&self) -> Option<usize> {
        self.methods.iter().filter_map(|method| method.line).min()
    }
}

fn class_files(directory: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        if path.is_dir() {
            class_files(&path, out);
        } else if path.extension().is_some_and(|extension| extension == "class") {
            out.push(path);
        }
    }
}

/// Every class file under the directories, by binary name with dots. The first directory that holds a class wins.
pub fn read(directories: &[PathBuf], names: ParameterNames) -> HashMap<String, CompiledClass> {
    let mut files = Vec::new();
    for directory in directories {
        class_files(directory, &mut files);
    }
    let parsed: Vec<(String, CompiledClass)> = files
        .par_iter()
        .filter_map(|file| {
            let data = std::fs::read(file).ok()?;
            let (name, mut class) = parse(&data)?;
            if class.generated || class.methods.iter().any(|method| method.generated) {
                class.info = super::classfile::parse(&data, names);
            }
            Some((name, class))
        })
        .collect();
    let mut classes = HashMap::new();
    for (name, class) in parsed {
        classes.entry(name).or_insert(class);
    }
    classes
}

/// A method's erased parameter types the way SpotBugs prints them: simple binary names, `[]` for arrays.
pub fn shown_parameters(descriptor: &str) -> Vec<String> {
    parameters_shown_as(descriptor, |name| {
        name.rsplit('/').next().unwrap_or_default().to_string()
    })
}

/// The parameter types of a method descriptor in source form, with `named` for the names of classes.
pub fn parameters_shown_as(descriptor: &str, named: impl Fn(&str) -> String) -> Vec<String> {
    let inside = descriptor
        .strip_prefix('(')
        .and_then(|rest| rest.split_once(')'))
        .map_or("", |(inside, _)| inside);
    let mut shown = Vec::new();
    let mut letters = inside.chars().peekable();
    while letters.peek().is_some() {
        let mut arrays = 0;
        while letters.next_if_eq(&'[').is_some() {
            arrays += 1;
        }
        let base = match letters.next() {
            Some('L') => named(&letters.by_ref().take_while(|letter| *letter != ';').collect::<String>()),
            Some(letter) => primitive(letter).to_string(),
            None => break,
        };
        shown.push(format!("{base}{}", "[]".repeat(arrays)));
    }
    shown
}

fn primitive(letter: char) -> &'static str {
    match letter {
        'Z' => "boolean",
        'B' => "byte",
        'C' => "char",
        'S' => "short",
        'I' => "int",
        'J' => "long",
        'F' => "float",
        'D' => "double",
        _ => "void",
    }
}
