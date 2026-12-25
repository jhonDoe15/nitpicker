//! The method of the class file that holds an access, and where SpotBugs meets that method among its class's methods.
//!
//! Measured: SpotBugs keeps a class's methods in a Java hash table keyed by name and descriptor, hash
//! `31 * (31 + descriptor.hashCode()) + name.hashCode()`, sized for every method of the class file (its
//! constructors, javac's default one, the methods javac makes of lambdas and the static initializer included):
//! 16 slots, doubled while the methods fill more than three quarters. It meets methods slot by slot, methods in one
//! slot in class-file order, and accesses in a method in the order of its code.
use super::super::Context;
use super::locks::Privates;
use crate::engine::source::{children, parent};
use crate::java::helpers::has_modifier;
use crate::java::types::model::{Type, flag};
use crate::java::types::scope::TYPE_DECLARATIONS;
use std::collections::HashMap;
use tree_sitter::Node;

/// Methods whose accesses SpotBugs leaves out, whatever their parameters.
const SKIPPED: &[&str] = &[
    "init",
    "initialize",
    "close",
    "dispose",
    "finalize",
    "readObject",
    "writeObject",
    "clone",
    "toString",
];

/// The code an access sits in.
pub enum Unit<'a> {
    Method(Node<'a>),
    Lambda(Node<'a>),
    /// A constructor, an initializer or a field's initial value.
    Construction,
    /// The body of an anonymous class.
    Anonymous,
}

/// The code around a node, and the `synchronized` statements around it in that code.
pub fn unit_of(node: Node) -> (Unit, Vec<Node>) {
    let mut monitors = Vec::new();
    let mut inside = node;
    let mut current = parent(node);
    while let Some(holder) = current {
        match holder.kind() {
            "synchronized_statement"
                if holder
                    .child_by_field_name("body")
                    .is_some_and(|body| body.id() == inside.id()) =>
            {
                monitors.push(holder)
            }
            "lambda_expression" => {
                return (
                    if anonymous(holder) {
                        Unit::Anonymous
                    } else {
                        Unit::Lambda(holder)
                    },
                    monitors,
                );
            }
            "method_declaration" => {
                return (
                    if anonymous(holder) {
                        Unit::Anonymous
                    } else {
                        Unit::Method(holder)
                    },
                    monitors,
                );
            }
            "class_body" | "enum_body" | "enum_body_declarations" | "interface_body" | "record_declaration" => {
                return (
                    if anonymous(holder) {
                        Unit::Anonymous
                    } else {
                        Unit::Construction
                    },
                    monitors,
                );
            }
            "constructor_declaration" | "compact_constructor_declaration" | "static_initializer" => {
                return (Unit::Construction, monitors);
            }
            _ => {}
        }
        inside = holder;
        current = parent(holder);
    }
    (Unit::Construction, monitors)
}

/// Whether a node sits in the body of an anonymous class.
fn anonymous(node: Node) -> bool {
    let mut current = parent(node);
    while let Some(holder) = current {
        if holder.kind() == "class_body" {
            return parent(holder)
                .is_some_and(|above| matches!(above.kind(), "object_creation_expression" | "enum_constant"));
        }
        if TYPE_DECLARATIONS.contains(&holder.kind()) {
            return false;
        }
        current = parent(holder);
    }
    false
}

fn java_hash(text: &str) -> u32 {
    text.encode_utf16()
        .fold(0u32, |hash, unit| hash.wrapping_mul(31).wrapping_add(u32::from(unit)))
}

fn slots(methods: usize) -> u32 {
    let mut size = 16u32;
    while methods * 4 > size as usize * 3 {
        size *= 2;
    }
    size
}

/// The erased type as a class-file descriptor.
pub fn descriptor(context: &Context, kind: Option<Type>) -> String {
    match kind.map(|kind| kind.erased()) {
        Some(Type::Array(element)) => format!("[{}", descriptor(context, Some(*element))),
        Some(Type::Primitive(name)) => match name {
            "int" => "I",
            "long" => "J",
            "boolean" => "Z",
            "byte" => "B",
            "char" => "C",
            "short" => "S",
            "float" => "F",
            "double" => "D",
            _ => "V",
        }
        .to_string(),
        Some(Type::Class(name, _)) => format!("L{};", super::super::names::binary(context, &name).replace('.', "/")),
        _ => "Ljava/lang/Object;".to_string(),
    }
}

/// Where each method that can hold an access comes in its class: slot, then place in the class file.
type Table = HashMap<usize, (u32, usize)>;

pub struct Units<'c, 'a> {
    pub context: &'c Context<'a>,
    tables: HashMap<String, Table>,
    pub privates: HashMap<String, Privates>,
}

impl<'c, 'a> Units<'c, 'a> {
    pub fn new(context: &'c Context<'a>) -> Self {
        Units {
            context,
            tables: HashMap::new(),
            privates: HashMap::new(),
        }
    }

    /// The class that holds the code and where SpotBugs meets it; `None` for code it does not count.
    pub fn place(&mut self, unit: &Unit<'a>) -> Option<(String, (u32, usize))> {
        let (code, class) = match unit {
            Unit::Method(method) => {
                let name = method.child_by_field_name("name").map(|name| self.context.text(name))?;
                if SKIPPED.contains(&name) {
                    return None;
                }
                let class = self.class_of(*method)?;
                if super::locks::construction_only(self, &class, *method) {
                    return None;
                }
                (*method, class)
            }
            Unit::Lambda(lambda) => (*lambda, self.context.compiled().lambda(*lambda)?.owner.clone()),
            _ => return None,
        };
        let table = self.table(&class)?;
        table.get(&code.id()).map(|order| (class, *order))
    }

    /// The class a method is declared in.
    pub fn class_of(&self, method: Node) -> Option<String> {
        let declaration = crate::engine::source::ancestor(method, TYPE_DECLARATIONS)?;
        self.context.resolver.scope.names.get(&declaration.id()).cloned()
    }

    fn table(&mut self, class: &str) -> Option<&Table> {
        if !self.tables.contains_key(class) {
            let declaration = *self.context.classes.get(class)?;
            let table = table(self.context, class, declaration);
            self.tables.insert(class.to_string(), table);
        }
        self.tables.get(class)
    }
}

/// The methods of a class file in javac's order: the default constructor when none is written, then the members,
/// the methods of lambdas, an enum's `$values`, then the static initializer. Each with its name and descriptor when it can hold an access.
fn table(context: &Context, class: &str, declaration: Node) -> Table {
    let mut methods: Vec<Option<(usize, String, String)>> = Vec::new();
    let body = declaration.child_by_field_name("body").or_else(|| {
        children(declaration)
            .into_iter()
            .find(|part| part.kind().ends_with("body"))
    });
    let members = body.map(super::super::place::members).unwrap_or_default();
    let interface = declaration.kind() == "interface_declaration";
    let constructors = members
        .iter()
        .filter(|member| member.kind().ends_with("constructor_declaration"))
        .count();
    if constructors == 0 && !interface {
        methods.push(None);
    }
    if declaration.kind() == "enum_declaration" {
        methods.extend([None, None]);
    }
    let mut initializer = declaration.kind() == "enum_declaration";
    for member in &members {
        match member.kind() {
            "method_declaration" => {
                methods.push(signature(context, *member).map(|(name, described)| (member.id(), name, described)))
            }
            "constructor_declaration" | "compact_constructor_declaration" => methods.push(None),
            "static_initializer" => initializer = true,
            "field_declaration" if has_modifier(*member, "static") => {
                initializer |= static_value(context, class, *member)
            }
            _ => {}
        }
    }
    methods.extend(lambdas(context, class, declaration).into_iter().map(Some));
    if declaration.kind() == "enum_declaration" {
        methods.push(None);
    }
    if initializer {
        methods.push(None);
    }
    let size = slots(methods.len());
    methods
        .iter()
        .enumerate()
        .filter_map(|(place, method)| {
            method
                .as_ref()
                .map(|(id, name, described)| (*id, place, name, described))
        })
        .map(|(id, place, name, described)| {
            let hash = 31u32
                .wrapping_mul(31u32.wrapping_add(java_hash(described)))
                .wrapping_add(java_hash(name));
            (id, ((hash ^ (hash >> 16)) & (size - 1), place))
        })
        .collect()
}

/// A static field javac sets in the static initializer: one with a value that is not a constant variable (a
/// `final` primitive or `String` set from a constant expression).
fn static_value(context: &Context, class: &str, declaration: Node) -> bool {
    let index = context.resolver.index;
    crate::java::helpers::declarators(declaration)
        .into_iter()
        .filter(|declarator| declarator.child_by_field_name("value").is_some())
        .any(|declarator| {
            let name = declarator
                .child_by_field_name("name")
                .map(|name| context.text(name))
                .unwrap_or_default();
            !index
                .field(class, name)
                .is_some_and(|(_, field)| field.flags & flag::FINAL != 0 && field.strict && field.folded.is_some())
        })
}

fn signature(context: &Context, method: Node) -> Option<(String, String)> {
    let name = context.text(method.child_by_field_name("name")?).to_string();
    let mut described = String::from("(");
    for parameter in method
        .child_by_field_name("parameters")
        .map(children)
        .unwrap_or_default()
    {
        if !parameter.kind().ends_with("parameter") || parameter.kind() == "receiver_parameter" {
            continue;
        }
        let written = parameter.child_by_field_name("type").or_else(|| {
            children(parameter)
                .into_iter()
                .find(|part| part.is_named() && part.kind().ends_with("type"))
        });
        let kind = written.and_then(|written| context.resolver.type_node(written));
        let kind = if parameter.kind() == "spread_parameter" {
            kind.map(|kind| Type::Array(Box::new(kind)))
        } else {
            kind
        };
        described.push_str(&descriptor(context, kind));
    }
    let returned = method
        .child_by_field_name("type")
        .and_then(|written| context.resolver.type_node(written));
    described.push(')');
    described.push_str(&descriptor(context, returned));
    Some((name, described))
}

/// The methods javac makes of the class's lambdas, the last numbered first.
fn lambdas(context: &Context, class: &str, declaration: Node) -> Vec<(usize, String, String)> {
    let compiled = context.compiled();
    let mut found = Vec::new();
    crate::engine::source::walk(declaration, |node| {
        if !matches!(node.kind(), "lambda_expression" | "method_reference") {
            return;
        }
        let Some(synthetic) = compiled.lambda(node).filter(|synthetic| synthetic.owner == class) else {
            return;
        };
        let Some(name) = synthetic.name.clone() else { return };
        let number: usize = name
            .rsplit('$')
            .next()
            .and_then(|number| number.parse().ok())
            .unwrap_or(usize::MAX);
        let parameters: String = compiled
            .lambda_parameters(context.resolver, node)
            .into_iter()
            .map(|kind| descriptor(context, kind))
            .collect();
        let returned = node
            .child_by_field_name("body")
            .and_then(|body| context.resolver.returned_type(body));
        let returned = match node.kind() {
            "lambda_expression" if void_target(context, node) => "V".to_string(),
            "lambda_expression" => descriptor(context, returned),
            _ => "Ljava/lang/Object;".to_string(),
        };
        found.push((number, node.id(), name, format!("({parameters}){returned}")));
    });
    found.sort_by_key(|(number, ..)| std::cmp::Reverse(*number));
    found
        .into_iter()
        .map(|(_, id, name, described)| (id, name, described))
        .collect()
}

/// Whether the interface a lambda implements returns nothing.
fn void_target(context: &Context, lambda: Node) -> bool {
    let Some(Type::Class(interface, _)) = context.resolver.lambda_target(lambda) else {
        return false;
    };
    let index = context.resolver.index;
    index
        .functional_method(&interface)
        .is_some_and(|(_, method)| matches!(method.returns, Type::Primitive("void")))
}
