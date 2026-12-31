//! Whether Error Prone's `UnsafeWildcard` can report anywhere in a run. The check reports a `? super L` type argument of
//! a class type `G<..>` when the bound B of G's parameter at that position is not `Object` and L is a type variable
//! that is no subtype of B, or B is a proper subtype of L. A wildcard reaches a type only through a declaration, written
//! in a source file or kept in a class file's `Signature`, so the gate looks at every such declaration of the run: if
//! each one is safe, no file can have a row. The rules are in `site_is_safe`, and those for a wildcard written in a
//! source file in `wildcard_is_safe`.
mod variables;

use super::classfile::{self, Member};
use super::index::TypeIndex;
use super::model::Type;
use super::scope::{FileScope, Resolver, TYPE_DECLARATIONS};
use super::wildcard_names::ClassFileNames;
use crate::engine::source::Up;
use crate::engine::source::{SourceFile, named_children, walk};
use rayon::prelude::*;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use variables::variable_keeps_bound;

/// A type parameter as a signature writes it: its name and its bounds, the class bound first, each as written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TypeParameter {
    pub name: String,
    pub bounds: Vec<String>,
}

/// A `? super L` type argument at `position` of the class type `generic`, read from a signature of a class file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Site {
    /// The internal name of G, a member class joined with `$`.
    pub generic: String,
    pub position: usize,
    /// L as written, such as `TU;` or `Ljava/lang/Integer;`.
    pub lower: String,
    /// The internal name of the class that holds the signature.
    pub owner: String,
    /// The type parameters of the method, when the signature is a method's.
    pub method: Vec<TypeParameter>,
    /// Whether the site sits in a bound of a type variable of the method that names that variable.
    pub self_bound: bool,
}

/// Reads the grammar of generic signatures and notes each `? super` argument it passes.
struct Walker<'a> {
    text: &'a str,
    at: usize,
    sites: Vec<(String, usize, String)>,
    variables: Vec<&'a str>,
    /// How many of the sites sit in a bound of a type parameter that names the parameter itself.
    self_bound: Vec<usize>,
}

impl<'a> Walker<'a> {
    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.at).copied()
    }

    fn expect(&mut self, wanted: u8) -> Option<()> {
        (self.peek()? == wanted).then(|| self.at += 1)
    }

    /// Reads up to one of the delimiters, which stays unread.
    fn until(&mut self, delimiters: &[u8]) -> Option<&'a str> {
        let rest = &self.text.as_bytes()[self.at..];
        let length = rest.iter().position(|byte| delimiters.contains(byte))?;
        let found = &self.text[self.at..self.at + length];
        self.at += length;
        Some(found)
    }

    /// A reference type: `Lpkg/Outer<..>.Inner<..>;`, `TName;` or an array of a type.
    fn reference(&mut self) -> Option<()> {
        match self.peek()? {
            b'L' => {
                self.at += 1;
                let mut name = self.until(b"<;.")?.to_string();
                loop {
                    if self.peek()? == b'<' {
                        self.arguments(&name)?;
                    }
                    match self.peek()? {
                        b'.' => {
                            self.at += 1;
                            name.push('$');
                            name.push_str(self.until(b"<;.")?);
                        }
                        _ => return self.expect(b';'),
                    }
                }
            }
            b'T' => {
                self.at += 1;
                let name = self.until(b";")?;
                self.variables.push(name);
                self.expect(b';')
            }
            b'[' => {
                self.at += 1;
                self.any_type()
            }
            _ => None,
        }
    }

    /// A base type or a reference type.
    fn any_type(&mut self) -> Option<()> {
        if matches!(self.peek()?, b'B' | b'C' | b'D' | b'F' | b'I' | b'J' | b'S' | b'Z') {
            self.at += 1;
            return Some(());
        }
        self.reference()
    }

    /// The type arguments of the class `generic`, from the `<`.
    fn arguments(&mut self, generic: &str) -> Option<()> {
        self.expect(b'<')?;
        let mut position = 0;
        while self.peek()? != b'>' {
            match self.peek()? {
                b'*' => self.at += 1,
                b'+' => {
                    self.at += 1;
                    self.reference()?;
                }
                b'-' => {
                    self.at += 1;
                    let start = self.at;
                    self.reference()?;
                    self.sites
                        .push((generic.to_string(), position, self.text[start..self.at].to_string()));
                }
                _ => self.reference()?,
            }
            position += 1;
        }
        self.expect(b'>')
    }

    /// The type parameters at the start of a class or method signature, if there are any.
    fn type_parameters(&mut self) -> Option<Vec<TypeParameter>> {
        let mut found = Vec::new();
        if self.peek() != Some(b'<') {
            return Some(found);
        }
        self.at += 1;
        while self.peek()? != b'>' {
            let name = self.until(b":")?.to_string();
            let mut bounds = Vec::new();
            while self.peek() == Some(b':') {
                self.at += 1;
                // A parameter bounded by interfaces only has an empty class bound.
                if self.peek()? == b':' {
                    continue;
                }
                let (start, first, named) = (self.at, self.sites.len(), self.variables.len());
                self.reference()?;
                if self.variables[named..].contains(&name.as_str()) {
                    self.self_bound.extend(first..self.sites.len());
                }
                bounds.push(self.text[start..self.at].to_string());
            }
            found.push(TypeParameter { name, bounds });
        }
        self.expect(b'>')?;
        Some(found)
    }

    fn at_end(&self) -> bool {
        self.at == self.text.len()
    }
}

/// The type parameters a class signature declares.
fn class_type_parameters(signature: &str) -> Option<Vec<TypeParameter>> {
    Walker {
        text: signature,
        at: 0,
        sites: Vec::new(),
        variables: Vec::new(),
        self_bound: Vec::new(),
    }
    .type_parameters()
}

/// The `? super` arguments of one signature, with the type parameters of the method for a method's.
fn signature_sites(member: Member, signature: &str, owner: &str) -> Option<Vec<Site>> {
    let mut walker = Walker {
        text: signature,
        at: 0,
        sites: Vec::new(),
        variables: Vec::new(),
        self_bound: Vec::new(),
    };
    let mut method = Vec::new();
    match member {
        Member::Field => walker.reference()?,
        Member::Class => {
            walker.type_parameters()?;
            while !walker.at_end() {
                walker.reference()?;
            }
        }
        Member::Method => {
            method = walker.type_parameters()?;
            walker.expect(b'(')?;
            while walker.peek()? != b')' {
                walker.any_type()?;
            }
            walker.expect(b')')?;
            if walker.peek()? == b'V' {
                walker.at += 1;
            } else {
                walker.any_type()?;
            }
            while walker.peek() == Some(b'^') {
                walker.at += 1;
                walker.reference()?;
            }
            walker.at_end().then_some(())?;
        }
    }
    let in_method = member == Member::Method;
    Some(
        walker
            .sites
            .into_iter()
            .enumerate()
            .map(|(at, (generic, position, lower))| {
                let self_bound = in_method && walker.self_bound.contains(&at);
                Site {
                    generic,
                    position,
                    lower,
                    owner: owner.to_string(),
                    method: method.clone(),
                    self_bound,
                }
            })
            .collect(),
    )
}

/// A site with the member whose signature holds it: its name (the class's for a class signature), what it is, its
/// access flags, and whether its class is an interface.
#[derive(Clone)]
pub(super) struct Placed {
    pub site: Site,
    pub member: String,
    pub kind: Member,
    pub access: u16,
    pub interface: bool,
}

/// The sites of a class file with their members; `None` entries are signatures that could not be read, which no rule
/// can call safe. A class whose bytes hold no `-L`, `-T` or `-[` has no site and is not parsed.
pub(super) fn class_file_placed(bytes: &[u8]) -> Vec<Option<Placed>> {
    if !bytes
        .windows(2)
        .any(|pair| pair[0] == b'-' && matches!(pair[1], b'L' | b'T' | b'['))
    {
        return Vec::new();
    }
    let Some(read) = classfile::signatures(bytes) else {
        return vec![None];
    };
    read.signatures
        .iter()
        .zip(read.members.iter().zip(&read.access))
        .flat_map(
            |((kind, signature), (member, access))| match signature_sites(*kind, signature, &read.name) {
                Some(found) => found
                    .into_iter()
                    .map(|site| {
                        let interface = read.interface;
                        Some(Placed {
                            site,
                            member: member.clone(),
                            kind: *kind,
                            access: *access,
                            interface,
                        })
                    })
                    .collect(),
                None => vec![None],
            },
        )
        .collect()
}

/// The sites of a class file; `None` entries are signatures that could not be read.
#[cfg(test)]
pub(super) fn class_file_sites(bytes: &[u8]) -> Vec<Option<Site>> {
    class_file_placed(bytes)
        .into_iter()
        .map(|placed| placed.map(|placed| placed.site))
        .collect()
}

/// Whether a class is a source class of the run, a class file, or not known to javac at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Declared {
    Missing,
    Source,
    ClassFile,
}

/// What the rules ask about the classes of a run; names are dotted, as the type index writes them.
pub(super) trait Classes {
    fn declared(&self, name: &str) -> Declared;
    /// The type parameters of a class file's class; `None` when they cannot be read.
    fn type_parameters(&self, name: &str) -> Option<Arc<Vec<TypeParameter>>>;
    /// Whether `name` has `of` among its ancestors, itself included.
    fn inherits(&self, name: &str, of: &str) -> bool;
    /// The class that bounds a source class's type parameter at `position`, `Object` when nothing else does; `None`
    /// for a bound with type arguments, several bounds or another variable.
    fn source_bound(&self, name: &str, position: usize) -> Option<String>;

    fn source_unbounded(&self, name: &str, position: usize) -> bool {
        self.source_bound(name, position).as_deref() == Some("java.lang.Object")
    }
}

const OBJECT_BOUND: &str = "Ljava/lang/Object;";

fn unbounded(parameter: &TypeParameter) -> bool {
    parameter.bounds.len() == 1 && parameter.bounds[0] == OBJECT_BOUND
}

/// The dotted name of the class a reference type names, its type arguments dropped.
fn erasure(reference: &str) -> Option<String> {
    let inner = reference.strip_prefix('L')?.strip_suffix(';')?;
    let mut name = String::new();
    let mut depth = 0;
    for character in inner.chars() {
        match character {
            '<' => depth += 1,
            '>' => depth -= 1,
            '.' if depth == 0 => name.push('$'),
            other if depth == 0 => name.push(other),
            _ => {}
        }
    }
    Some(classfile::dotted(&name))
}

/// The one class bound of a type parameter when it has one bound, which is a class type.
fn single_class_bound(parameter: &TypeParameter) -> Option<String> {
    match parameter.bounds.as_slice() {
        [only] => erasure(only),
        _ => None,
    }
}

/// The type parameters the name of a type variable can stand for, nearest scope first: the method's, the class's, each
/// class around it.
fn variable_parameter(site: &Site, name: &str, classes: &impl Classes) -> Option<TypeParameter> {
    let found = |parameters: &[TypeParameter]| parameters.iter().find(|parameter| parameter.name == name).cloned();
    if let Some(parameter) = found(&site.method) {
        return Some(parameter);
    }
    let mut owner = site.owner.as_str();
    loop {
        if let Some(parameter) = classes
            .type_parameters(&classfile::dotted(owner))
            .and_then(|parameters| found(&parameters))
        {
            return Some(parameter);
        }
        owner = owner.rsplit_once('$')?.0;
    }
}

/// Whether a `? super L` argument at a position whose parameter has the one class bound `bound` keeps within it.
fn lower_keeps_bound(site: &Site, bound: &str, classes: &impl Classes) -> bool {
    if let Some(variable) = site.lower.strip_prefix('T').and_then(|rest| rest.strip_suffix(';')) {
        let Some(erased) = variable_parameter(site, variable, classes)
            .as_ref()
            .and_then(single_class_bound)
        else {
            return false;
        };
        return erased == bound || classes.inherits(&erased, bound);
    }
    match erasure(&site.lower) {
        Some(erased) => erased != bound && classes.inherits(&erased, bound),
        None => false,
    }
}

/// A site is safe when Error Prone cannot report it, whatever the code around it does:
/// 1. G is unknown to the run: javac cannot load it either.
/// 2. G is a source class: safe when its parameter at the position has no bound but `Object`, unsafe otherwise.
/// 3. G's parameter at the position is bounded by `Object` only: safe.
/// 4. Otherwise the parameter needs exactly one bound B, a class type.
/// 5. L a type variable: safe when its one class bound is B or inherits B (a variable of the method, the class or a
///    class around it). When B has type arguments, a bound of B's own class must hold no wildcard and no other
///    variable, and belong to a variable of a named class, not of the method, and not be the raw class.
/// 6. L a class type: safe when it is B itself, B having no type arguments, or when it is not B's class and inherits
///    it.
/// 7. Anything else is unsafe.
///
/// A site in a bound of a method's type variable that names the variable itself (`<T extends G<? super T>>`) is safe
/// too: Error Prone looks at the types javac infers for the variables, and javac never takes such a bound as one. The
/// bound mentions the variable, so it is not a proper bound when the variable is resolved: the variable takes the types
/// of the arguments, or else a fresh type variable, whose type arguments Error Prone finds none of.
pub(super) fn site_is_safe(site: &Site, classes: &impl Classes) -> bool {
    if site.self_bound {
        return true;
    }
    let generic = classfile::dotted(&site.generic);
    match classes.declared(&generic) {
        Declared::Missing => return true,
        Declared::Source => return classes.source_unbounded(&generic, site.position),
        Declared::ClassFile => {}
    }
    let Some(parameters) = classes.type_parameters(&generic) else {
        return false;
    };
    let Some(parameter) = parameters.get(site.position) else {
        return false;
    };
    if unbounded(parameter) {
        return true;
    }
    let Some(bound) = single_class_bound(parameter) else {
        return false;
    };
    if parameter.bounds[0].contains('<') {
        return lower_keeps_generic_bound(site, &bound, classes);
    }
    site.lower == parameter.bounds[0] || lower_keeps_bound(site, &bound, classes)
}

/// Whether a reference type holds no wildcard and no type variable but `variable`: no other variable can stand for a
/// wildcard there, as `K<?, Base<?>>` makes `P extends Base<S>` take `Base<?>`.
fn only_names(reference: &str, variable: &str) -> bool {
    let mut walker = Walker {
        text: reference,
        at: 0,
        sites: Vec::new(),
        variables: Vec::new(),
        self_bound: Vec::new(),
    };
    walker.reference().is_some()
        && walker.at_end()
        && !reference.contains(['*', '+', '-'])
        && walker.variables.iter().all(|name| *name == variable)
}

/// Whether a class is local or anonymous: its variables may be those of the method around it.
fn local_owner(owner: &str) -> bool {
    owner
        .split('$')
        .skip(1)
        .any(|part| part.starts_with(|first: char| first.is_ascii_digit()))
}

/// Whether a `? super L` argument keeps within a bound with type arguments whose class is `bound`. Error Prone compares
/// L with the bound as G declares it, G's own type variables unreplaced, and no type a source file can write or infer
/// holds those variables. So a type that a class's variable bounded by `bound`'s class takes is a supertype of that
/// bound only through a wildcard argument of its own bound. A method's variable can also take the raw class, through a
/// raw argument of an unchecked call (`take(null, rawEnum)` for `<E extends Enum<E>>`), and a variable bounded by the
/// raw class takes it as written (`K<Enum>` for `K<C extends Enum>`). A type below a subclass of
/// `bound`'s class, raw or not, or a class type below it, is never one.
fn lower_keeps_generic_bound(site: &Site, bound: &str, classes: &impl Classes) -> bool {
    if let Some(variable) = site.lower.strip_prefix('T').and_then(|rest| rest.strip_suffix(';')) {
        let Some(own) = variable_parameter(site, variable, classes) else {
            return false;
        };
        let Some(erased) = single_class_bound(&own) else {
            return false;
        };
        if erased == bound {
            let of_method = site.method.iter().any(|parameter| parameter.name == variable);
            let raw = !own.bounds[0].contains('<');
            return !of_method && !raw && !local_owner(&site.owner) && only_names(&own.bounds[0], variable);
        }
        return classes.inherits(&erased, bound);
    }
    match erasure(&site.lower) {
        Some(erased) => erased != bound && classes.inherits(&erased, bound),
        None => false,
    }
}

/// Whether a `? super` argument written in a source file at `position` of the class `generic` is safe: G is a class file
/// whose parameter there is bounded by `Object` only.
fn written_is_safe(generic: &str, position: usize, classes: &impl Classes) -> bool {
    match classes.declared(generic) {
        Declared::Missing => false,
        Declared::Source => classes.source_unbounded(generic, position),
        Declared::ClassFile => classes
            .type_parameters(generic)
            .is_some_and(|parameters| parameters.get(position).is_some_and(unbounded)),
    }
}

/// The classes of a type index, with the type parameters of each class file read once.
pub(super) struct Indexed<'a> {
    index: &'a TypeIndex,
    parameters: Mutex<HashMap<String, Option<Arc<Vec<TypeParameter>>>>>,
}

impl<'a> Indexed<'a> {
    pub fn new(index: &'a TypeIndex) -> Indexed<'a> {
        Indexed {
            index,
            parameters: Mutex::new(HashMap::new()),
        }
    }

    fn read_parameters(&self, name: &str) -> Option<Arc<Vec<TypeParameter>>> {
        let read = classfile::signatures(&self.index.class_bytes(name)?)?;
        let parameters = match read.signatures.iter().find(|(member, _)| *member == Member::Class) {
            Some((_, signature)) => class_type_parameters(signature)?,
            None => Vec::new(),
        };
        Some(Arc::new(parameters))
    }
}

impl Classes for Indexed<'_> {
    fn declared(&self, name: &str) -> Declared {
        if self.index.from_source(name) {
            Declared::Source
        } else if self.index.has(name) {
            Declared::ClassFile
        } else {
            Declared::Missing
        }
    }

    fn type_parameters(&self, name: &str) -> Option<Arc<Vec<TypeParameter>>> {
        if let Some(known) = self.parameters.lock().ok()?.get(name) {
            return known.clone();
        }
        let read = self.read_parameters(name);
        self.parameters.lock().ok()?.insert(name.to_string(), read.clone());
        read
    }

    fn inherits(&self, name: &str, of: &str) -> bool {
        self.index.lineage(name).iter().any(|ancestor| ancestor == of)
    }

    fn source_bound(&self, name: &str, position: usize) -> Option<String> {
        self.index.get(name)?.source_bounds.get(position)?.clone()
    }
}

/// The simple names through which an unsafe `? super` argument of a class file, the JDK's included, reaches a source
/// file: the field or method whose signature holds it (a default method of an interface too), or the class for a
/// constructor. A private member reaches no source file. A static method of an interface is not inherited, so a call
/// to it spells the interface or imports it, and its name counts only in files that spell the interface. A generic
/// abstract method of an interface is reached by its name too: no lambda implements a generic method, and Error Prone
/// does not look at method references. `None` when a site cannot be read, or sits where no name leads to it: in a class
/// signature (its members inherit it) or in another abstract method of an interface (a lambda implements it unnamed).
/// Empty: every site is safe or private. Read on its own here for the tests; runs read it in the class scan.
#[cfg(test)]
pub(super) fn class_file_names(index: &TypeIndex) -> Option<ClassFileNames> {
    names_of_placed(index, index.scan_class_files(class_file_placed))
}

/// `class_file_names` from the sites the class files hold, read already.
pub(super) fn names_of_placed(index: &TypeIndex, placed: Vec<Option<Placed>>) -> Option<ClassFileNames> {
    let classes = Indexed::new(index);
    let mut names = ClassFileNames::default();
    for found in placed {
        let found = found?;
        let private = found.kind != Member::Class && found.access & classfile::ACC_PRIVATE != 0;
        if private || site_is_safe(&found.site, &classes) {
            continue;
        }
        let binary = found.site.owner.rsplit('/').next().unwrap_or_default();
        let simple = binary.rsplit('$').next().unwrap_or_default().to_string();
        match found.kind {
            Member::Class => return None,
            Member::Method if found.interface && found.access & classfile::ACC_STATIC != 0 => {
                names
                    .qualified
                    .entry(binary.to_string())
                    .or_default()
                    .insert(found.member);
            }
            Member::Method
                if found.interface && found.access & classfile::ACC_ABSTRACT != 0 && found.site.method.is_empty() =>
            {
                return None;
            }
            Member::Method if found.member == "<init>" => {
                names.names.insert(simple);
            }
            _ => {
                names.names.insert(found.member);
            }
        }
    }
    Some(names)
}

/// The position of a type argument among the arguments of its list, comments not counted.
fn argument_position(list: tree_sitter::Node, argument: tree_sitter::Node) -> Option<usize> {
    named_children(list)
        .into_iter()
        .filter(|part| !part.kind().ends_with("comment"))
        .position(|part| part.id() == argument.id())
}

/// Whether the file declares a local class of that simple name, which the name may stand for where the resolver
/// gives the class outside.
fn declared_locally(node: tree_sitter::Node, file: &SourceFile, name: &str) -> bool {
    let simple = name.rsplit('.').next().unwrap_or(name);
    let mut root = node;
    while let Some(parent) = root.up() {
        root = parent;
    }
    let mut found = false;
    walk(root, |part| {
        found |= TYPE_DECLARATIONS.contains(&part.kind())
            && crate::engine::source::ancestor(part, &["block", "constructor_body"]).is_some()
            && part
                .child_by_field_name("name")
                .is_some_and(|own| file.text_of(own) == simple);
    });
    found
}

/// Whether the `? super` wildcard is an argument of a generic type whose class has an unbounded parameter there, whose
/// lower bound is a class its parameter's bound cannot be a subtype of, or whose lower bound is a type variable that
/// keeps that bound (`variables`).
fn wildcard_is_safe(resolver: &Resolver, classes: &Indexed, wildcard: tree_sitter::Node) -> bool {
    let Some(list) = wildcard.up().filter(|parent| parent.kind() == "type_arguments") else {
        return false;
    };
    let Some(generic) = list.up().filter(|parent| parent.kind() == "generic_type") else {
        return false;
    };
    let named = generic.named_child(0).and_then(|name| resolver.type_node(name));
    let (Some(Type::Class(name, _)), Some(position)) = (named, argument_position(list, wildcard)) else {
        return false;
    };
    if declared_locally(wildcard, resolver.file, &name) {
        return false;
    }
    written_is_safe(&name, position, classes)
        || written_lower_is_safe(resolver, classes, &name, position, wildcard)
        || variable_keeps_bound(resolver, classes, &name, position, wildcard)
}

/// Whether a written `? super L` keeps the bound B of a class file's parameter whatever type holds it: L is a class
/// whose arguments, if any, are all `?`, and B's class, every supertype of it known, has no supertype L. Error Prone
/// reports a class-type L only when B is a proper subtype of L, and finds nothing more to check inside L.
fn written_lower_is_safe(
    resolver: &Resolver,
    classes: &Indexed,
    generic: &str,
    position: usize,
    wildcard: tree_sitter::Node,
) -> bool {
    if classes.declared(generic) != Declared::ClassFile {
        return false;
    }
    let lower = crate::engine::source::named_children(wildcard)
        .into_iter()
        .rfind(|part| !part.kind().ends_with("comment"));
    let Some(Type::Class(lower, arguments)) = lower.and_then(|lower| resolver.generic_type_node(lower)) else {
        return false;
    };
    if lower == "java.lang.Object" || !arguments.iter().all(|argument| *argument == Type::Wildcard) {
        return false;
    }
    let Some(parameters) = classes.type_parameters(generic) else {
        return false;
    };
    let Some(bound) = parameters.get(position).and_then(single_class_bound) else {
        return false;
    };
    let lineage = classes.index.lineage(&bound);
    lineage.iter().all(|ancestor| classes.index.has(ancestor)) && !lineage.contains(&lower)
}

/// Whether a written node is a `? super` wildcard.
pub fn super_wildcard(node: tree_sitter::Node) -> bool {
    node.kind() == "wildcard"
        && crate::engine::source::children(node)
            .iter()
            .any(|part| part.kind() == "super")
}

/// Whether every unicode escape of a file decodes to a character outside ASCII or a control character below space
/// other than a line end, and sits in a string, character or comment, where it cannot spell a keyword, a name or a
/// delimiter. Other escapes can change how javac reads the file.
pub fn harmless_escapes(file: &SourceFile) -> bool {
    let bytes = file.text.as_bytes();
    let root = file.tree.root_node();
    let mut at = 0;
    while let Some(found) = file.text[at..].find("\\u") {
        let start = at + found;
        at = start + 2;
        let slashes = bytes[..start].iter().rev().take_while(|byte| **byte == b'\\').count();
        if slashes % 2 == 1 {
            continue;
        }
        let mut digits = start + 2;
        while bytes.get(digits) == Some(&b'u') {
            digits += 1;
        }
        let Some(code) = file
            .text
            .get(digits..digits + 4)
            .and_then(|hex| u32::from_str_radix(hex, 16).ok())
        else {
            return false;
        };
        if code < 0x80 && (code >= 0x20 || matches!(code, 0x0a | 0x0d)) {
            return false;
        }
        let Some(holder) = root.descendant_for_byte_range(start, digits + 4) else {
            return false;
        };
        let inside = |node: tree_sitter::Node| {
            matches!(
                node.kind(),
                "string_literal"
                    | "character_literal"
                    | "line_comment"
                    | "block_comment"
                    | "text_block"
                    | "string_fragment"
                    | "multiline_string_fragment"
            )
        };
        if !inside(holder)
            && crate::engine::source::ancestor(holder, &["string_literal", "character_literal", "text_block"]).is_none()
        {
            return false;
        }
    }
    true
}

/// The `? super` wildcards written in a file that `wildcard_is_safe` cannot clear.
pub(super) fn unsafe_sites<'t>(
    file: &'t SourceFile,
    scope: &FileScope,
    index: &TypeIndex,
    classes: &Indexed,
) -> Vec<tree_sitter::Node<'t>> {
    let mut found = Vec::new();
    if !file.text.contains("super") {
        return found;
    }
    let resolver = Resolver::new(index, file, scope);
    walk(file.tree.root_node(), |node| {
        if super_wildcard(node) && !wildcard_is_safe(&resolver, classes, node) {
            found.push(node);
        }
    });
    found
}

/// Whether a `? super` wildcard written in the sources is unsafe. A unicode escape can spell `super`, so a file with
/// one that is not plainly harmless counts as unsafe. The sources are the outlines the project is built from, which
/// keep the method bodies that hold a `? super` wildcard or an escape.
pub(super) fn sources_unsafe(files: &[SourceFile], scopes: &[FileScope], index: &TypeIndex) -> bool {
    let classes = Indexed::new(index);
    files.par_iter().zip(scopes).any(|(file, scope)| {
        (file.text.contains("\\u")
            && !harmless_escapes(file)
            && super::wildcard_names::spells_wildcard(&super::wildcard_names::decoded(&file.text)))
            || !unsafe_sites(file, scope, index, &classes).is_empty()
    })
}

/// Whether `? super` wildcards written in a source file can break the bound they fill, and the type parameters of
/// class files, read once per class.
pub struct WrittenSafety<'a>(Indexed<'a>);

impl<'a> WrittenSafety<'a> {
    pub fn new(index: &'a TypeIndex) -> WrittenSafety<'a> {
        WrittenSafety(Indexed::new(index))
    }

    /// Whether no type the wildcard stands for can break the bound it fills; see `wildcard_is_safe`.
    pub fn safe(&self, resolver: &Resolver, wildcard: tree_sitter::Node) -> bool {
        wildcard_is_safe(resolver, &self.0, wildcard)
    }

    /// The type parameters of a class file's class, each bound as its signature writes it.
    pub fn class_file_parameters(&self, name: &str) -> Option<Arc<Vec<TypeParameter>>> {
        self.0.type_parameters(name)
    }

    /// The generic signatures of a class file's methods of that name.
    pub fn method_signatures(&self, class: &str, method: &str) -> Option<Vec<String>> {
        let read = classfile::signatures(&self.0.index.class_bytes(class)?)?;
        Some(
            read.signatures
                .iter()
                .zip(&read.members)
                .filter(|((kind, _), name)| *kind == Member::Method && *name == method)
                .map(|((_, text), _)| text.clone())
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct World {
        classes: HashMap<String, (Declared, Vec<TypeParameter>, Vec<String>)>,
    }

    fn parameter(name: &str, bounds: &[&str]) -> TypeParameter {
        TypeParameter {
            name: name.to_string(),
            bounds: bounds.iter().map(ToString::to_string).collect(),
        }
    }

    impl World {
        fn with(mut self, name: &str, declared: Declared, parameters: Vec<TypeParameter>, ancestors: &[&str]) -> World {
            self.classes.insert(
                name.to_string(),
                (
                    declared,
                    parameters,
                    ancestors.iter().map(ToString::to_string).collect(),
                ),
            );
            self
        }
    }

    impl Classes for World {
        fn declared(&self, name: &str) -> Declared {
            self.classes.get(name).map_or(Declared::Missing, |class| class.0)
        }
        fn type_parameters(&self, name: &str) -> Option<Arc<Vec<TypeParameter>>> {
            self.classes.get(name).map(|class| Arc::new(class.1.clone()))
        }
        fn source_bound(&self, name: &str, position: usize) -> Option<String> {
            let parameter = self.classes.get(name)?.1.get(position)?;
            unbounded(parameter).then(|| "java.lang.Object".to_string())
        }

        fn inherits(&self, name: &str, of: &str) -> bool {
            self.classes
                .get(name)
                .is_some_and(|class| class.2.iter().any(|ancestor| ancestor == of))
        }
    }

    const NUMBER: &str = "Ljava/lang/Number;";

    fn site(generic: &str, position: usize, lower: &str) -> Site {
        Site {
            generic: generic.to_string(),
            position,
            lower: lower.to_string(),
            owner: "p/Owner".to_string(),
            method: Vec::new(),
            self_bound: false,
        }
    }

    fn sites(member: Member, signature: &str) -> Vec<(String, usize, String)> {
        signature_sites(member, signature, "p/Owner")
            .expect("reads")
            .into_iter()
            .map(|found| (found.generic, found.position, found.lower))
            .collect()
    }

    fn triple(generic: &str, position: usize, lower: &str) -> (String, usize, String) {
        (generic.to_string(), position, lower.to_string())
    }

    #[test]
    fn the_walk_finds_arguments_at_any_depth_and_position() {
        assert_eq!(
            sites(Member::Field, "Lp/Box<TT;-TU;>;"),
            vec![triple("p/Box", 1, "TU;")]
        );
        assert_eq!(
            sites(Member::Field, "Ljava/util/Map<-Ljava/util/List<-TT;>;+Lp/A<*>;>;"),
            vec![
                triple("java/util/List", 0, "TT;"),
                triple("java/util/Map", 0, "Ljava/util/List<-TT;>;")
            ]
        );
        assert_eq!(sites(Member::Field, "[Lp/Box<-TU;>;"), vec![triple("p/Box", 0, "TU;")]);
        assert_eq!(
            sites(Member::Field, "Lp/Outer<-TA;>.Inner<-[I>;"),
            vec![triple("p/Outer", 0, "TA;"), triple("p/Outer$Inner", 0, "[I")]
        );
        assert_eq!(sites(Member::Field, "Lp/Plain;"), Vec::<(String, usize, String)>::new());
    }

    #[test]
    fn the_walk_reads_class_method_and_throws_signatures() {
        assert_eq!(
            sites(Member::Class, "<T:Ljava/lang/Object;>Ljava/lang/Object;Lp/Face<-TT;>;"),
            vec![triple("p/Face", 0, "TT;")]
        );
        let found = signature_sites(
            Member::Method,
            "<U:Ljava/lang/Object;E:Ljava/lang/Exception;>([[ILp/Box<-TU;>;)Lp/Box<-TU;>;^TE;",
            "p/Owner",
        )
        .expect("reads");
        assert_eq!(found.len(), 2);
        assert_eq!(
            found[0].method,
            vec![
                parameter("U", &[OBJECT_BOUND]),
                parameter("E", &["Ljava/lang/Exception;"])
            ]
        );
        assert!(
            signature_sites(Member::Method, "()V", "p/Owner")
                .expect("reads")
                .is_empty()
        );
        assert!(
            signature_sites(Member::Method, "(I)V^Lp/Boom;", "p/Owner")
                .expect("reads")
                .is_empty()
        );
        let fixed = signature_sites(Member::Method, "(Lp/Box<-Lp/Plain;>;)V", "p/Owner").expect("reads");
        assert!(fixed[0].method.is_empty());
    }

    #[test]
    fn type_parameters_keep_every_bound_and_the_interface_only_form() {
        let read = class_type_parameters("<T:Ljava/lang/Object;S::Ljava/lang/Comparable<TS;>;R:Ljava/lang/Number;:Ljava/io/Serializable;>Ljava/lang/Object;").expect("reads");
        assert_eq!(
            read,
            vec![
                parameter("T", &[OBJECT_BOUND]),
                parameter("S", &["Ljava/lang/Comparable<TS;>;"]),
                parameter("R", &[NUMBER, "Ljava/io/Serializable;"])
            ]
        );
        assert_eq!(class_type_parameters("Ljava/lang/Object;"), Some(Vec::new()));
    }

    #[test]
    fn sites_in_a_method_bound_naming_its_own_variable_are_marked() {
        let marked = |signature: &str| -> Vec<bool> {
            signature_sites(Member::Method, signature, "p/Owner")
                .expect("reads")
                .into_iter()
                .map(|found| found.self_bound)
                .collect()
        };
        assert_eq!(
            marked("<T:Lp/Prov<-TT;TC;>;C:Lp/Ctx;>(Ljava/lang/Class<TT;>;)TT;"),
            vec![true]
        );
        assert_eq!(marked("<T::Ljava/util/List<Lp/Box<-TT;>;>;>()TT;"), vec![true]);
        assert_eq!(
            marked("<T:Lp/Prov<-TU;>;U:Ljava/lang/Object;>(Lp/Box<-TT;>;)V"),
            vec![false, false]
        );
        assert_eq!(marked("<T:Lp/Prov<-TTT;>;TT:Ljava/lang/Object;>()V"), vec![false]);
        let class = signature_sites(Member::Class, "<T:Lp/Prov<-TT;>;>Ljava/lang/Object;", "p/Owner").expect("reads");
        assert!(
            class.iter().all(|found| !found.self_bound),
            "class variables are not marked"
        );
        let mut found = site("p/Box", 0, "Ljava/lang/String;");
        found.self_bound = true;
        assert!(site_is_safe(&found, &world()));
    }

    #[test]
    fn unreadable_signatures_are_refused() {
        for text in ["", "Lp/Box<-TU;", "Lp/Box<", "Lp/Box<-Q>;", "<T", "<T:>V", "X"] {
            assert!(signature_sites(Member::Field, text, "p/Owner").is_none(), "{text}");
        }
        assert!(signature_sites(Member::Method, "(I", "p/Owner").is_none());
        assert!(signature_sites(Member::Method, "(I)Vjunk", "p/Owner").is_none());
        assert!(class_type_parameters("<T:Lp/A").is_none());
    }

    #[test]
    fn a_class_without_the_marks_is_not_read_and_a_broken_one_is_unsafe() {
        assert!(class_file_sites(b"\xca\xfe\xba\xbe no wildcard here").is_empty());
        assert_eq!(class_file_sites(b"junk -L"), vec![None]);
    }

    fn world() -> World {
        World::default()
            .with(
                "p.Free",
                Declared::ClassFile,
                vec![parameter("T", &[OBJECT_BOUND])],
                &[],
            )
            .with("p.Box", Declared::ClassFile, vec![parameter("T", &[NUMBER])], &[])
            .with(
                "p.Two",
                Declared::ClassFile,
                vec![parameter("T", &[NUMBER, "Ljava/io/Serializable;"])],
                &[],
            )
            .with(
                "p.Generic",
                Declared::ClassFile,
                vec![parameter("T", &["Ljava/lang/Comparable<TT;>;"])],
                &[],
            )
            .with("p.Src", Declared::Source, vec![parameter("T", &[NUMBER])], &[])
            .with("p.Open", Declared::Source, vec![parameter("T", &[OBJECT_BOUND])], &[])
            .with(
                "java.lang.Integer",
                Declared::ClassFile,
                Vec::new(),
                &["java.lang.Integer", "java.lang.Number"],
            )
            .with(
                "java.lang.Number",
                Declared::ClassFile,
                Vec::new(),
                &["java.lang.Number"],
            )
            .with(
                "p.Owner",
                Declared::ClassFile,
                vec![
                    parameter("C", &["Ljava/lang/Integer;"]),
                    parameter("D", &[OBJECT_BOUND]),
                    parameter("F", &[NUMBER, "Ljava/io/Serializable;"]),
                ],
                &[],
            )
            .with("p.Owner.Inner", Declared::ClassFile, Vec::new(), &[])
    }

    #[test]
    fn each_rule_decides_a_site() {
        let world = world();
        assert!(site_is_safe(&site("q/Gone", 0, "TU;"), &world), "1: unknown G");
        assert!(
            !site_is_safe(&site("p/Src", 0, "Ljava/lang/Integer;"), &world),
            "2: source G"
        );
        assert!(
            site_is_safe(&site("p/Open", 0, "TU;"), &world),
            "2: source G, Object bound"
        );
        assert!(site_is_safe(&site("p/Free", 0, "TU;"), &world), "3: Object bound");
        assert!(
            !site_is_safe(&site("p/Two", 0, "Ljava/lang/Integer;"), &world),
            "4: two bounds"
        );
        assert!(
            !site_is_safe(&site("p/Generic", 0, "Ljava/lang/Integer;"), &world),
            "4: bound with arguments"
        );
        assert!(
            !site_is_safe(&site("p/Box", 3, "Ljava/lang/Integer;"), &world),
            "4: no such position"
        );
        assert!(
            site_is_safe(&site("p/Box", 0, "Ljava/lang/Integer;"), &world),
            "6: subtype of B"
        );
        assert!(site_is_safe(&site("p/Box", 0, NUMBER), &world), "6: L equal to B");
        assert!(
            !site_is_safe(&site("p/Box", 0, "Ljava/lang/Number<TX;>;"), &world),
            "6: L with arguments"
        );
        assert!(
            !site_is_safe(&site("p/Box", 0, "Ljava/lang/String;"), &world),
            "6: unrelated class"
        );
        assert!(
            !site_is_safe(&site("p/Box", 0, "[Ljava/lang/Integer;"), &world),
            "7: array"
        );
        assert!(
            !site_is_safe(&site("p/Box", 0, "Lp/Plain<TX;>"), &world),
            "7: not a reference type"
        );
    }

    #[test]
    fn a_type_variable_is_looked_up_in_the_method_then_the_class_then_the_classes_around() {
        let world = world();
        let with_method = |parameters: Vec<TypeParameter>| Site {
            method: parameters,
            ..site("p/Box", 0, "TX;")
        };
        assert!(
            site_is_safe(&with_method(vec![parameter("X", &["Ljava/lang/Integer;"])]), &world),
            "method variable"
        );
        assert!(
            !site_is_safe(&with_method(vec![parameter("X", &[OBJECT_BOUND])]), &world),
            "Object-bounded variable"
        );
        assert!(
            site_is_safe(&with_method(vec![parameter("X", &[NUMBER])]), &world),
            "variable bounded by B itself"
        );
        assert!(
            site_is_safe(
                &Site {
                    lower: "TC;".to_string(),
                    ..site("p/Box", 0, "")
                },
                &world
            ),
            "class variable"
        );
        assert!(
            !site_is_safe(
                &Site {
                    lower: "TD;".to_string(),
                    ..site("p/Box", 0, "")
                },
                &world
            ),
            "class variable bounded by Object"
        );
        assert!(
            !site_is_safe(
                &Site {
                    lower: "TF;".to_string(),
                    ..site("p/Box", 0, "")
                },
                &world
            ),
            "two bounds"
        );
        assert!(
            !site_is_safe(
                &Site {
                    lower: "TZ;".to_string(),
                    ..site("p/Box", 0, "")
                },
                &world
            ),
            "unknown variable"
        );
        let inner = Site {
            owner: "p/Owner$Inner".to_string(),
            lower: "TC;".to_string(),
            ..site("p/Box", 0, "")
        };
        assert!(site_is_safe(&inner, &world), "variable of the class around");
        let lost = Site {
            owner: "p/Lost$Inner".to_string(),
            ..inner
        };
        assert!(!site_is_safe(&lost, &world), "classes around are unknown");
    }

    #[test]
    fn a_bound_with_type_arguments_is_kept_by_variables_of_its_class_naming_only_themselves() {
        let world = World::default()
            .with(
                "p.Gen",
                Declared::ClassFile,
                vec![parameter("T", &["Lp/Base<TT;>;"])],
                &[],
            )
            .with(
                "p.Base",
                Declared::ClassFile,
                vec![parameter("T", &[OBJECT_BOUND])],
                &["p.Base"],
            )
            .with(
                "p.Derived",
                Declared::ClassFile,
                vec![parameter("T", &[OBJECT_BOUND])],
                &["p.Derived", "p.Base"],
            )
            .with(
                "p.Leaf",
                Declared::ClassFile,
                Vec::new(),
                &["p.Leaf", "p.Derived", "p.Base"],
            );
        let with_method = |bounds: &[&str]| Site {
            method: vec![parameter("X", bounds), parameter("S", &[OBJECT_BOUND])],
            ..site("p/Gen", 0, "TX;")
        };
        let of_class = |owner: &str| Site {
            owner: owner.to_string(),
            ..site("p/Gen", 0, "TC;")
        };
        let world = world.with(
            "p.Owner",
            Declared::ClassFile,
            vec![parameter("C", &["Lp/Base<TC;>;"])],
            &[],
        );
        assert!(
            site_is_safe(&of_class("p/Owner"), &world),
            "F-bound of the same class, a class's variable"
        );
        assert!(
            site_is_safe(&of_class("p/Owner$Inner"), &world),
            "a variable of the class around"
        );
        assert!(
            !site_is_safe(&of_class("p/Owner$1"), &world),
            "an anonymous class may see a method's variable"
        );
        assert!(
            !site_is_safe(&of_class("p/Owner$1Local"), &world),
            "a local class may see a method's variable"
        );
        assert!(
            !site_is_safe(&with_method(&["Lp/Base<TX;>;"]), &world),
            "a method's variable can be inferred raw"
        );
        assert!(
            !site_is_safe(&with_method(&["Lp/Base<Ljava/lang/String;>;"]), &world),
            "raw for a method's variable too"
        );
        assert!(
            site_is_safe(&with_method(&["Lp/Derived<TS;>;"]), &world),
            "a subclass may name any variable"
        );
        let class_bound = |bound: &str| {
            let world = World::default().with(
                "p.Gen",
                Declared::ClassFile,
                vec![parameter("T", &["Lp/Base<TT;>;"])],
                &[],
            );
            let world = world.with(
                "p.Owner",
                Declared::ClassFile,
                vec![parameter("C", &[bound]), parameter("S", &[OBJECT_BOUND])],
                &[],
            );
            site_is_safe(&of_class("p/Owner"), &world)
        };
        assert!(
            class_bound("Lp/Base<Ljava/lang/String;>;"),
            "same class, plain argument"
        );
        assert!(!class_bound("Lp/Base;"), "the raw class");
        assert!(!class_bound("Lp/Base<*>;"), "same class with a wildcard");
        assert!(!class_bound("Lp/Base<+TC;>;"), "same class with a bounded wildcard");
        assert!(!class_bound("Lp/Base<TS;>;"), "same class naming another variable");
        assert!(!class_bound("Lp/Base<Lp/Base<TS;>;>;"), "another variable nested");
        assert!(
            !site_is_safe(&with_method(&[OBJECT_BOUND]), &world),
            "Object-bounded variable"
        );
        assert!(!site_is_safe(&with_method(&["Lp/Other;"]), &world), "unrelated bound");
        assert!(
            !site_is_safe(&with_method(&["Lp/Base<TX;>;", "Ljava/io/Serializable;"]), &world),
            "two bounds"
        );
        assert!(
            site_is_safe(&site("p/Gen", 0, "Lp/Leaf;"), &world),
            "class below the bound's class"
        );
        assert!(
            site_is_safe(&site("p/Gen", 0, "Lp/Derived<*>;"), &world),
            "subclass with a wildcard"
        );
        assert!(
            !site_is_safe(&site("p/Gen", 0, "Lp/Base<Lp/Leaf;>;"), &world),
            "the bound's own class"
        );
        assert!(
            !site_is_safe(&site("p/Gen", 0, "Ljava/lang/Object;"), &world),
            "above the bound"
        );
    }

    #[test]
    fn an_erasure_keeps_the_class_and_drops_the_arguments() {
        assert_eq!(
            erasure("Lp/Outer<TA;>.Inner<Lq/B<TC;>;>;").as_deref(),
            Some("p.Outer.Inner")
        );
        assert_eq!(erasure("TA;"), None);
    }

    #[test]
    fn a_source_wildcard_is_safe_only_on_a_class_file_with_an_unbounded_parameter() {
        let world = world();
        assert!(written_is_safe("p.Free", 0, &world));
        assert!(!written_is_safe("p.Free", 1, &world));
        assert!(!written_is_safe("p.Box", 0, &world));
        assert!(!written_is_safe("p.Src", 0, &world));
        assert!(written_is_safe("p.Open", 0, &world));
        assert!(!written_is_safe("q.Gone", 0, &world));
    }

    fn built(text: &str) -> super::super::project::JavaProject {
        let tree = crate::engine::runner::parse_text(text, &crate::java::Java).expect("parses");
        let names = crate::java::grammar::names::escaped(text, &tree);
        let file = SourceFile {
            path: "A.java".to_string(),
            text: text.to_string(),
            tree,
            names,
            lone_returns: Vec::new(),
            above: Default::default(),
            patterns: Default::default(),
        };
        super::super::project::build(std::slice::from_ref(&file), &crate::engine::Options::default())
    }

    #[test]
    fn the_source_walk_keeps_class_file_sites_with_unbounded_parameters_off() {
        assert!(!built("import java.util.Comparator;\nclass A<T> { Comparator<? super T> c; void m(java.util.List<? super Integer> l) {} }\n").index.source_super_wildcards);
        assert!(!built("class A { int none; }\n").index.source_super_wildcards);
        assert!(
            !built("class A { String s = \"\\u0073\"; }\n")
                .index
                .source_super_wildcards
        );
    }

    #[test]
    fn the_source_walk_refuses_what_it_cannot_resolve() {
        for text in [
            "class A<U> { Box<? super U> f; }\nclass Box<T extends Number> {}\n",
            "class A<U> { Missing<? super U> f; }\n",
            "class A { void m() { Object o = (Box<? super Integer>) null; } }\nclass Box<T extends Number> {}\n",
            "class A { void m(java.util.List<? super Integer> l) { Gone<? super Integer> g = null; } }\n",
            "class A { void m() { this.<? super Integer>id(); } }\n",
            "class A<U> { java.util.List<\\u003f super U> l; }\n",
        ] {
            assert!(built(text).index.source_super_wildcards, "{text}");
        }
    }

    #[test]
    fn the_second_argument_position_counts_past_a_comment() {
        let text = "class A { java.util.Map<String, /* c */ ? super Integer> m; }\n";
        assert!(!built(text).index.source_super_wildcards);
    }
}
