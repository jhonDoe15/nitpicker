//! What Lombok adds to source classes when javac runs it: the getters and setters it writes, and the types of `val` and
//! `var` locals. Used only for runs over code compiled with Lombok (`Options::lombok`). With the build's class files
//! (`--classes`), `compiled_members::add_written` replaces the re-derived methods of a class that has one with what
//! the class file holds and drops those it does not, so the re-derivation only stands in for runs without class files.
use super::model::{ClassInfo, Detail, Field, Method, MethodParts, Type, flag};
use super::scope::Resolver;
use crate::engine::source::children;
use crate::java::fields::Fields;
use crate::java::helpers::{declarators, has_modifier, modifiers};
use crate::wording::{capitalized, decapitalized};
use tree_sitter::Node;

#[cfg(test)]
mod tests;

/// What a class or field asks Lombok to write: an accessor's access bits, `None` inside for `AccessLevel.NONE`.
#[derive(Default, Clone)]
struct Asked {
    getter: Option<Option<u16>>,
    setter: Option<Option<u16>>,
    data: bool,
    value: bool,
    equals: bool,
    naming: Option<Naming>,
}

/// How `@Accessors` names the accessors: without `get`, `is` and `set`, after taking off one of the prefixes.
#[derive(Default, Clone)]
struct Naming {
    fluent: bool,
    chain: bool,
    prefixes: Vec<String>,
}

fn accessor(name: &str, parameters: Vec<Type>, returns: Type, generic: Type, access: u16) -> Method {
    let is_static = access & 8 != 0;
    let flags = match access & 7 {
        1 => flag::PUBLIC,
        2 => flag::PRIVATE,
        4 => flag::PROTECTED,
        _ => 0,
    };
    Method::from(MethodParts {
        name: name.to_string(),
        generic_parameters: parameters.clone(),
        parameters,
        returns,
        generic_returns: generic,
        type_parameters: Vec::new(),
        type_bounds: Vec::new(),
        package_private: access & 7 == 0,
        is_abstract: false,
        is_static,
        is_private: access & 2 != 0,
        varargs: false,
        shown: String::new(),
        nullable_parameters: 0,
        flags: flags | if is_static { flag::STATIC } else { 0 },
        throws: Vec::new(),
        names: Vec::new(),
        detail: Detail {
            access,
            generated: true,
            ..Detail::default()
        },
        contract: String::new(),
        starts: false,
    })
}

fn setter(name: &str, field: Field, returns: Type, access: u16) -> Method {
    let mut method = accessor(name, vec![field.kind], returns.clone(), returns, access);
    method.generic_parameters = vec![field.generic];
    method.names = vec![field.name];
    method
}

/// The access bits an `AccessLevel` argument asks for, `None` for `NONE`.
fn level(arguments: &str) -> Option<u16> {
    let named = |level: &str| {
        arguments
            .split(|c: char| !c.is_alphanumeric() && c != '_')
            .any(|word| word == level)
    };
    match () {
        () if named("NONE") => None,
        () if named("PRIVATE") => Some(2),
        () if named("PROTECTED") => Some(4),
        () if named("PACKAGE") || named("MODULE") => Some(0),
        () => Some(1),
    }
}

/// The values of `key = ...` in annotation arguments: one string or a braced list of strings.
fn strings(arguments: &str, key: &str) -> Vec<String> {
    let Some(at) = arguments.find(key) else {
        return Vec::new();
    };
    let rest = arguments[at + key.len()..].trim_start();
    let Some(rest) = rest.strip_prefix('=') else {
        return Vec::new();
    };
    let rest = rest.trim_start();
    let end = if rest.starts_with('{') {
        rest.find('}')
    } else {
        rest.find([',', ')'])
    };
    let value = &rest[..end.unwrap_or(rest.len())];
    value.split('"').skip(1).step_by(2).map(str::to_string).collect()
}

fn naming(arguments: &str) -> Naming {
    let set = |key: &str| {
        arguments.find(key).is_some_and(|at| {
            arguments[at + key.len()..]
                .trim_start()
                .trim_start_matches('=')
                .trim_start()
                .starts_with("true")
        })
    };
    let fluent = set("fluent");
    Naming {
        fluent,
        chain: fluent || set("chain"),
        prefixes: strings(arguments, "prefix"),
    }
}

/// The property of a field after a prefix comes off, or `None` when prefixes are listed and none fits.
fn unprefixed<'a>(field: &'a str, prefixes: &[String]) -> Option<&'a str> {
    if prefixes.is_empty() {
        return Some(field);
    }
    prefixes.iter().find_map(|prefix| {
        let rest = field.strip_prefix(prefix.as_str())?;
        let letter = prefix.chars().last().is_some_and(char::is_alphabetic);
        let fits = !rest.is_empty() && (!letter || rest.chars().next().is_some_and(|c| !c.is_lowercase()));
        fits.then_some(rest)
    })
}

/// The names Lombok gives the getter and setter of a field: a `boolean` field `isOpen` has `isOpen` and `setOpen`.
fn names(field: &str, boolean: bool, naming: &Naming) -> Option<(String, String)> {
    let base = unprefixed(field, &naming.prefixes)?;
    if naming.fluent {
        let name = decapitalized(base);
        return Some((name.clone(), name));
    }
    let rest = base
        .strip_prefix("is")
        .filter(|rest| boolean && rest.chars().next().is_some_and(char::is_uppercase));
    let property = rest.map_or_else(|| capitalized(base), str::to_string);
    Some((
        format!("{}{property}", if boolean { "is" } else { "get" }),
        format!("set{property}"),
    ))
}

impl Resolver<'_> {
    pub fn lombok_name(&self, written: &str, name: &str) -> bool {
        let full = [format!("lombok.{name}"), format!("lombok.experimental.{name}")];
        if full.iter().any(|path| path == written) {
            return true;
        }
        written == name
            && match self.scope.single.get(name) {
                Some(imported) => full.contains(imported),
                None => self
                    .scope
                    .on_demand
                    .iter()
                    .any(|package| package == "lombok" || package == "lombok.experimental"),
            }
    }

    /// Whether a local declared with the type `written` takes the type of its value, as `var` and Lombok's `val` do.
    pub fn inferred_local(&self, written: &str) -> bool {
        written == "var" || (self.index.lombok && ["val", "var"].iter().any(|name| self.lombok_name(written, name)))
    }

    fn asked(&self, declaration: Node) -> Asked {
        let mut asked = Asked::default();
        let annotations = modifiers(declaration).map_or_default(children);
        for annotation in annotations
            .into_iter()
            .filter(|child| matches!(child.kind(), "marker_annotation" | "annotation"))
        {
            let Some(name) = annotation.field("name").map(|name| self.file.text_of(name)) else {
                continue;
            };
            let arguments = annotation
                .field("arguments")
                .map_or_default(|arguments| self.file.text_of(arguments));
            match () {
                () if self.lombok_name(name, "Getter") => asked.getter = Some(level(arguments)),
                () if self.lombok_name(name, "Setter") => asked.setter = Some(level(arguments)),
                () if self.lombok_name(name, "Data") => asked.data = true,
                () if self.lombok_name(name, "Value") => asked.value = true,
                () if self.lombok_name(name, "EqualsAndHashCode") => asked.equals = true,
                () if self.lombok_name(name, "Accessors") => asked.naming = Some(naming(arguments)),
                () => {}
            }
        }
        asked
    }

    /// Adds the `log` field PMD gives every class annotated with `@lombok.extern.slf4j.Slf4j`, Lombok on the class path
    /// or not.
    pub fn slf4j_field(&self, declaration: Node, info: &mut ClassInfo) {
        if !self
            .annotation_names(declaration)
            .iter()
            .any(|name| name == "lombok.extern.slf4j.Slf4j")
        {
            return;
        }
        let logger = Type::class("org.slf4j.Logger");
        info.fields.push(Field {
            name: "log".to_string(),
            kind: logger.clone(),
            generic: logger,
            constant: None,
            number: None,
            fixed: None,
            strict: false,
            is_private: true,
            mock: false,
            annotations: Vec::new(),
            guards: Vec::new(),
            folded: None,
            null_constant: false,
            type_marks: Vec::new(),
            flags: flag::STATIC | flag::FINAL,
        });
    }

    /// Adds the getters and setters Lombok writes for `declaration` to `info`, which already holds its own members,
    /// marked `Detail::generated` so that a class file can replace them.
    pub fn lombok_members(&self, declaration: Node, info: &mut ClassInfo) {
        if !self.index.lombok || !matches!(declaration.kind(), "class_declaration" | "enum_declaration") {
            return;
        }
        let class = self.asked(declaration);
        let Some(body) = declaration.field("body") else { return };
        let mut members = children(body);
        members.extend(
            members
                .clone()
                .into_iter()
                .filter(|child| child.kind() == "enum_body_declarations")
                .flat_map(children),
        );
        for member in members
            .into_iter()
            .filter(|member| member.kind() == "field_declaration")
        {
            let asked = Accessors::of(&class, &self.asked(member), member);
            let names = declarators(member).into_iter().filter_map(|one| one.field("name"));
            for name in names {
                asked.add(info, self.file.text_of(name));
            }
        }
        if class.data || class.value || class.equals {
            add_equality(info);
        }
        let own = Type::class(&info.name);
        info.setter_like |= info
            .methods
            .iter()
            .any(|method| !method.is_static && super::model::setter_name(&method.name) && method.returns != own);
    }
}

const DEEP_ANNOTATION_COPIES: [u32; 3] = [1, 18, 38];

/// Whether a Lombok version copies annotations onto what it writes sharing their names and arguments: before 1.18.38.
pub fn shares_annotations(version: &str) -> bool {
    let parts: Vec<u32> = version
        .split(['.', '-'])
        .take(3)
        .map(|part| part.parse().unwrap_or(0))
        .collect();
    parts.as_slice() < DEEP_ANNOTATION_COPIES.as_slice()
}

/// The accessors Lombok writes for the fields of one declaration.
struct Accessors {
    /// The access bits of the getters and setters it writes.
    getter: Option<u16>,
    setter: Option<u16>,
    naming: Naming,
    is_static: bool,
}

impl Accessors {
    fn of(class: &Asked, own: &Asked, member: Node) -> Accessors {
        let is_static = has_modifier(member, "static");
        let fixed = has_modifier(member, "final") || class.value;
        let public = |given: bool| given.then_some(Some(1));
        let of_class = |asked: Option<Option<u16>>, given: bool| asked.or(public(given)).filter(|_| !is_static);
        let getter = own.getter.or(of_class(class.getter, class.data || class.value));
        let setter = own.setter.or(of_class(class.setter, class.data)).filter(|_| !fixed);
        Accessors {
            getter: getter.flatten(),
            setter: setter.flatten(),
            naming: own.naming.clone().or(class.naming.clone()).unwrap_or_default(),
            is_static,
        }
    }

    fn add(&self, info: &mut ClassInfo, name: &str) {
        let Some(field) = info.fields.iter().find(|field| field.name == name).cloned() else {
            return;
        };
        let boolean = field.kind == Type::Primitive("boolean");
        let Some((read, write)) = names(name, boolean, &self.naming) else {
            return;
        };
        let other = (boolean && !self.naming.fluent && read.starts_with("is")).then(|| format!("get{}", &read[2..]));
        let getter_exists = is_written(info, &read, 0) || other.is_some_and(|other| is_written(info, &other, 0));
        let add_setter = self.setter.filter(|_| !is_written(info, &write, 1));
        let statics = if self.is_static { 8 } else { 0 };
        if let Some(access) = self.getter.filter(|_| !getter_exists) {
            let (kind, generic) = (field.kind.clone(), field.generic.clone());
            info.methods
                .push(accessor(&read, Vec::new(), kind, generic, access | statics));
        }
        if let Some(access) = add_setter {
            let returns = if self.naming.chain && !self.is_static {
                Type::class(&info.name)
            } else {
                Type::Primitive("void")
            };
            info.methods.push(setter(&write, field, returns, access | statics));
        }
    }
}

/// Whether the class has a method that keeps Lombok from writing one: the same name in any case, and as many
/// parameters.
fn is_written(info: &ClassInfo, method: &str, count: usize) -> bool {
    info.methods
        .iter()
        .any(|known| known.name.eq_ignore_ascii_case(method) && (known.parameters.len() == count || known.varargs))
}

/// Adds `equals` and `hashCode`, unless the class declares one of them.
fn add_equality(info: &mut ClassInfo) {
    let declared = |name: &str, count: usize| {
        info.methods
            .iter()
            .any(|known| !known.is_static && known.name == name && known.parameters.len() == count)
    };
    if declared("equals", 1) || declared("hashCode", 0) {
        return;
    }
    let (boolean, int) = (Type::Primitive("boolean"), Type::Primitive("int"));
    let object = Type::class(super::model::OBJECT);
    info.methods.extend([
        accessor("equals", vec![object], boolean.clone(), boolean, 1),
        accessor("hashCode", Vec::new(), int.clone(), int, 1),
    ]);
}
