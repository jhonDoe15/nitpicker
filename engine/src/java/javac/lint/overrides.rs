//! `deprecation` and `removal` that come from declarations rather than uses: a method that overrides or implements
//! a deprecated one, a constructor that calls a deprecated superclass constructor without writing `super()`, and
//! `@Deprecated` on a local variable or parameter, where it has no effect.
use super::shown::{annotated_parameters, class_shown, method_shown};
use super::uses::found::{Deprecated, Found, Place};
use super::{DEPRECATION, Lint, status};
use crate::engine::source::{children, parent};
use crate::java::fields::Fields;
use crate::java::helpers::has_modifier;
use crate::java::types::model::{ClassInfo, Method, OBJECT, Type, flag};
use crate::java::types::scope::TYPE_DECLARATIONS;
use tree_sitter::Node;

const VARIABLES: &[&str] = &[
    "local_variable_declaration",
    "formal_parameter",
    "spread_parameter",
    "catch_formal_parameter",
    "resource",
];

pub fn check(lint: &Lint) {
    crate::engine::source::walk(lint.file.tree.root_node(), |node| {
        let body = match node.kind() {
            "object_creation_expression" | "enum_constant" => node
                .field("body")
                .or_else(|| children(node).into_iter().find(|part| part.kind() == "class_body")),
            kind if TYPE_DECLARATIONS.contains(&kind) && kind != "annotation_type_declaration" => node.field("body"),
            kind if VARIABLES.contains(&kind) => {
                no_effect(lint, node);
                None
            }
            _ => None,
        };
        let Some(body) = body else { return };
        let Some(origin) = lint.scope.names.get(&node.id()) else {
            return;
        };
        if lint.index.get(origin).is_none() {
            lint.hand_back(&[DEPRECATION, super::REMOVAL], node, "class not in the index");
            return;
        }
        let methods = declared_methods(body);
        for method in &methods {
            overriding(lint, origin, *method);
        }
        implementing(lint, origin, node, &methods);
    });
}

fn declared_methods(body: Node) -> Vec<Node> {
    let mut found = Vec::new();
    for member in children(body) {
        match member.kind() {
            "method_declaration" => found.push(member),
            "enum_body_declarations" => found.extend(
                children(member)
                    .into_iter()
                    .filter(|part| part.kind() == "method_declaration"),
            ),
            _ => {}
        }
    }
    found
}

fn is_abstract(method: &Method) -> bool {
    method.is_abstract || method.flags & flag::ABSTRACT != 0
}

/// The name and erased parameters of a method declared in the class `origin`.
#[derive(Clone, Copy)]
struct Signature<'a> {
    origin: &'a str,
    name: &'a str,
    parameters: &'a [Type],
}

impl<'a> Signature<'a> {
    fn of(origin: &'a str, method: &'a Method) -> Signature<'a> {
        Signature {
            origin,
            name: &method.name,
            parameters: &method.parameters,
        }
    }

    /// Whether `method`, declared in `class`, has the signature as a type of the origin class sees it.
    fn fits(&self, lint: &Lint, class: &str, method: &Method) -> bool {
        let Signature {
            origin,
            name,
            parameters,
        } = *self;
        if method.name != name || method.parameters.len() != parameters.len() || method.is_static || method.is_private {
            return false;
        }
        if method.parameters == parameters {
            return true;
        }
        let own = lint.index.get(origin).map_or_default(|info| {
            info.type_parameters
                .iter()
                .map(|(name, _)| Type::Variable(name.clone()))
                .collect()
        });
        let map = lint.index.member_map(&Type::Class(origin.to_string(), own), class);
        let generic = method.generic_parameters.iter();
        let erased: Vec<Type> = generic.map(|kind| kind.substitute(&map).erased()).collect();
        erased == parameters
    }
}

/// The method a class has or inherits from its superclasses with a signature: javac's `implementation`.
fn implementation<'a>(lint: &'a Lint, start: &str, signature: Signature) -> Option<(&'a ClassInfo, &'a Method)> {
    let mut chain = lint.index.superclasses(start);
    if !chain.iter().any(|class| class == OBJECT) {
        chain.push(OBJECT.to_string());
    }
    for class in chain {
        let info = lint.index.get(&class)?;
        let found: Vec<&Method> = info
            .methods
            .iter()
            .filter(|method| signature.fits(lint, &class, method))
            .collect();
        if let Some(method) = found.iter().find(|method| !is_abstract(method)).or(found.first()) {
            return Some((info, method));
        }
    }
    None
}

/// javac skips a deprecated method in a supertype when the superclass already overrides it or inherits it, where the
/// same warning was given or skipped: `isDeprecatedOverrideIgnorable`.
fn ignorable(lint: &Lint, origin: &ClassInfo, declaring: &ClassInfo, method: &Method) -> bool {
    if origin.name == OBJECT {
        return true;
    }
    let superclass = origin.superclass.clone().unwrap_or(OBJECT.to_string());
    let signature = Signature::of(&origin.name, method);
    let found = implementation(lint, &superclass, signature);
    if declaring.is_interface {
        return !origin.interfaces.contains(&declaring.name) && found.is_some();
    }
    found.is_none_or(|(class, _)| class.name != declaring.name)
}

/// A method that overrides a deprecated method that is not abstract.
fn overriding(lint: &Lint, origin: &str, declaration: Node) {
    if has_modifier(declaration, "static") {
        return hiding(lint, origin, declaration);
    }
    if has_modifier(declaration, "private") {
        return;
    }
    let (Some(name), Some(info)) = (declaration.field("name"), lint.index.get(origin)) else {
        return;
    };
    let name_text = lint.file.text_of(name);
    let signature = Signature {
        origin,
        name: name_text,
        parameters: &lint.resolver.parameters(declaration.field("parameters")).0,
    };
    for class in lint.index.lineage(origin).iter().skip(1) {
        let Some(declaring) = lint.index.get(class) else {
            lint.hand_back(
                &[DEPRECATION, super::REMOVAL],
                declaration,
                "supertype not in the index",
            );
            continue;
        };
        for method in declaring
            .methods
            .iter()
            .filter(|method| !is_abstract(method) && signature.fits(lint, class, method))
        {
            let Some(removal) = status(method.flags, &method.detail.annotations) else {
                continue;
            };
            if lint.outermost(class) == lint.outermost(origin) || ignorable(lint, info, declaring, method) {
                continue;
            }
            report(
                lint,
                Place {
                    line: Lint::line(name),
                    node: declaration,
                },
                removal,
                Found::new(class, method),
            );
        }
    }
}

/// A static method that hides the nearest static method of a superclass with its signature.
fn hiding(lint: &Lint, origin: &str, declaration: Node) {
    let Some(name) = declaration.field("name") else { return };
    let name_text = lint.file.text_of(name);
    let parameters = lint.resolver.parameters(declaration.field("parameters")).0;
    let Some(superclass) = lint.index.get(origin).and_then(|info| info.superclass.clone()) else {
        return;
    };
    for class in lint.index.superclasses(&superclass) {
        let Some(declaring) = lint.index.get(&class) else {
            lint.hand_back(
                &[DEPRECATION, super::REMOVAL],
                declaration,
                "superclass not in the index",
            );
            return;
        };
        let hidden = declaring.methods.iter().find(|method| {
            method.is_static && !method.is_private && method.name == name_text && method.parameters == parameters
        });
        if let Some(method) = hidden {
            if let Some(removal) = status(method.flags, &method.detail.annotations)
                && lint.outermost(&class) != lint.outermost(origin)
            {
                report(
                    lint,
                    Place {
                        line: Lint::line(name),
                        node: declaration,
                    },
                    removal,
                    Found::new(&class, method),
                );
            }
            return;
        }
    }
}

/// An abstract deprecated method of a supertype that the class implements, with a method of its own or one it
/// inherits: javac's `checkImplementations`. An inherited one is reported at the class.
fn implementing(lint: &Lint, origin: &str, declaration: Node, methods: &[Node]) {
    let Some(info) = lint.index.get(origin) else { return };
    for class in lint.index.lineage(origin).iter() {
        let Some(holder) = lint
            .index
            .get(class)
            .filter(|holder| holder.is_interface || holder.flags & flag::ABSTRACT != 0)
        else {
            continue;
        };
        for method in holder
            .methods
            .iter()
            .filter(|method| is_abstract(method) && !method.is_static)
        {
            let Some(removal) = status(method.flags, &method.detail.annotations) else {
                continue;
            };
            let Some((implementer, found)) = implementation(lint, origin, Signature::of(origin, method)) else {
                continue;
            };
            if (implementer.name == holder.name && std::ptr::eq(found, method))
                || implementer.is_interface != info.is_interface
            {
                continue;
            }
            if lint.outermost(&holder.name) == lint.outermost(&implementer.name)
                || ignorable(lint, info, holder, method)
            {
                continue;
            }
            if !removal && status(found.flags, &found.detail.annotations).is_some() {
                continue;
            }
            let own = (implementer.name == origin)
                .then(|| methods.iter().find(|node| declares(lint, **node, found)))
                .flatten();
            let at = match own {
                Some(node) => Place {
                    line: node.field("name").map_or(Lint::line(*node), Lint::line),
                    node: *node,
                },
                None => Place {
                    line: keyword_line(declaration),
                    node: declaration,
                },
            };
            report(lint, at, removal, Found::new(&holder.name, method));
        }
    }
}

fn declares(lint: &Lint, node: Node, method: &Method) -> bool {
    node.field("name")
        .is_some_and(|name| lint.file.text_of(name) == method.name)
        && lint.resolver.parameters(node.field("parameters")).0 == method.parameters
}

fn report(lint: &Lint, at: Place, removal: bool, found: Found) {
    let Found { declaring, method } = found;
    let shown = if annotated_parameters(lint.index, declaring, method) {
        None
    } else {
        method_shown(lint.index, declaring, method, &[])
    };
    match shown {
        Some(symbol) => lint.warn(&Deprecated {
            at,
            removal,
            symbol,
            location: class_shown(lint.index, declaring),
        }),
        None => lint.hand_back(&[DEPRECATION, super::REMOVAL], at.node, "parameter types not known"),
    }
}

/// The line javac gives a class's own code: its `class`, `interface`, `enum` or `record` keyword, or `new`.
fn keyword_line(declaration: Node) -> usize {
    let keyword = children(declaration)
        .into_iter()
        .find(|part| matches!(part.kind(), "class" | "interface" | "enum" | "record" | "new"));
    keyword.map_or(Lint::line(declaration), Lint::line)
}

/// A constructor of a class that does not start with `this(...)` or `super(...)` calls the superclass's constructor
/// without arguments, at its body.
pub fn implicit_super(lint: &Lint, constructor: Node) {
    let Some(body) = constructor.field("body") else { return };
    if parent(constructor)
        .and_then(parent)
        .is_none_or(|holder| holder.kind() != "class_declaration")
    {
        return;
    }
    let first = body
        .named_children(&mut body.walk())
        .find(|part| !part.kind().ends_with("comment"));
    if first.is_some_and(|first| first.kind() == "explicit_constructor_invocation") {
        return;
    }
    super_call(lint, constructor, Lint::line(body), constructor);
}

/// A class without a constructor gets one that calls the superclass's constructor without arguments, at its keyword.
pub fn default_constructor(lint: &Lint, declaration: Node) {
    let Some(body) = declaration.field("body") else { return };
    if children(body)
        .iter()
        .any(|member| member.kind() == "constructor_declaration")
    {
        return;
    }
    super_call(lint, body, keyword_line(declaration), declaration);
}

fn super_call(lint: &Lint, at: Node, line: usize, user: Node) {
    if let Some(found) = lint.resolver.resolve_implicit_super(at) {
        Found::of(&found).used(lint, Place { line, node: user }, &[]);
        return;
    }
    let own = crate::java::types::scope::enclosing_types(lint.scope, at)
        .into_iter()
        .next();
    let superclass = own
        .and_then(|own| lint.index.get(&own)?.superclass.clone())
        .unwrap_or(OBJECT.to_string());
    let deprecated = lint.index.get(&superclass).is_none_or(|info| {
        info.methods
            .iter()
            .any(|method| method.name == "<init>" && status(method.flags, &method.detail.annotations).is_some())
    });
    if deprecated {
        lint.hand_back(&[DEPRECATION, super::REMOVAL], at, "implicit super() not resolved");
    }
}

/// `@Deprecated` on a local variable or a parameter.
fn no_effect(lint: &Lint, declaration: Node) {
    if !crate::java::types::deprecation::annotated(lint.file, declaration) || lint.quiet(declaration) {
        return;
    }
    let names: Vec<Node> = match declaration.kind() {
        "local_variable_declaration" => declaration
            .children_by_field_name("declarator", &mut declaration.walk())
            .filter_map(|part| part.field("name"))
            .collect(),
        "spread_parameter" => children(declaration)
            .into_iter()
            .filter(|part| part.kind() == "variable_declarator")
            .filter_map(|part| part.field("name"))
            .collect(),
        _ => declaration.field("name").into_iter().collect(),
    };
    let record = parent(declaration)
        .filter(|list| list.kind() == "formal_parameters")
        .and_then(parent)
        .filter(|holder| holder.kind() == "record_declaration");
    for name in names {
        let line = record.map_or_else(
            || Lint::line(name),
            |record| {
                let at = crate::java::errorprone::nodes::class_position(record);
                record
                    .descendant_for_byte_range(at, at)
                    .map_or(Lint::line(record), Lint::line)
            },
        );
        lint.report(
            line,
            DEPRECATION,
            "@Deprecated annotation has no effect on this variable declaration".to_string(),
        );
    }
}
