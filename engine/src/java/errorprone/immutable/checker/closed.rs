//! `checkClosedTypes`: what a lambda, anonymous class or local class of an `@Immutable` interface reaches outside
//! itself. Error Prone scans the tree once: a variable counts as its own only when its declaration was seen before
//! the use, `this.field` is a read of the field, and a bare call of an instance method reaches the class whose
//! `this` it would be called on.
use super::super::super::Context;
use super::super::classes::{index_field_quiet, pretty};
use super::super::safety::{plus, thread_safe};
use super::super::written::{Written, from_type_at, written};
use super::NAME;
use super::scope::{container_parameters, type_or_super_immutable};
use crate::engine::source::{children, parent};
use crate::java::javac::locals::{Found, Scopes, declaration, is_use};
use crate::java::types::expr::Binding;
use crate::java::types::model::{Type, flag};
use crate::java::types::scope::{enclosing_type, enclosing_types};
use tree_sitter::Node;

enum Closed<'t> {
    /// The declaration, the name and the first use.
    Local(Node<'t>, String, Node<'t>),
    Field(String, String),
    /// `this` or `super` of a class.
    Own(String, &'static str),
}

struct Scan<'c, 't> {
    context: &'c Context<'c>,
    tree: Node<'t>,
    scopes: &'c Scopes<'t>,
    closed: Vec<Closed<'t>>,
    methods: Vec<(String, Vec<String>)>,
    unsure: bool,
}

fn inside(outer: Node, inner: Node) -> bool {
    outer.start_byte() <= inner.start_byte() && inner.end_byte() <= outer.end_byte()
}

impl<'t> Scan<'_, 't> {
    fn add(&mut self, found: Closed<'t>) {
        let same = |known: &Closed| match (known, &found) {
            (Closed::Local(a, ..), Closed::Local(b, ..)) => a.id() == b.id(),
            (Closed::Field(a, x), Closed::Field(b, y)) => a == b && x == y,
            (Closed::Own(a, x), Closed::Own(b, y)) => a == b && x == y,
            _ => false,
        };
        if !self.closed.iter().any(same) {
            self.closed.push(found);
        }
    }

    /// The field an identifier or `this.name` reads: its class and whether it is static.
    fn field(&mut self, usage: Node<'t>, name: &str) {
        let Some(Binding::Field(_, info, field)) = self.context.resolver.binding(usage, name) else {
            self.unsure = true;
            return;
        };
        if field.flags & flag::STATIC != 0 {
            return;
        }
        let declared =
            super::super::vars::class_node(self.context, &info.name).filter(|class| inside(self.tree, *class));
        if declared
            .and_then(|class| field_declarator(self.context, class, name))
            .is_some_and(|at| at < usage.start_byte())
        {
            return;
        }
        self.add(Closed::Field(info.name.clone(), field.name.clone()));
    }

    fn identifier(&mut self, node: Node<'t>) {
        if !is_use(node) {
            return;
        }
        let name = self.context.text(node).to_string();
        match declaration(self.context.resolver, self.scopes, node, &name) {
            Some(Found::Local(declared)) => {
                if !(inside(self.tree, declared) && declared.start_byte() < node.start_byte()) {
                    self.add(Closed::Local(declared, name, node));
                }
            }
            Some(Found::Field) => self.field(node, &name),
            None => {
                if let Some(Binding::Field(..)) = self.context.resolver.binding(node, &name) {
                    self.field(node, &name);
                }
            }
        }
    }

    fn own(&mut self, node: Node<'t>, word: &'static str) {
        match enclosing_type(self.context.file, self.context.resolver.scope, node) {
            Some(class) => self.add(Closed::Own(class, word)),
            None => self.unsure = true,
        }
    }

    /// A call without a receiver of an instance method: the innermost class around it that is a subtype of the
    /// method's class, unless that is the scanned class itself.
    fn bare_call(&mut self, call: Node<'t>, own: Option<&str>) {
        let Some(found) = self.context.resolver.resolve_call(call) else {
            self.unsure = true;
            return;
        };
        if found.method.is_static {
            return;
        }
        let index = self.context.resolver.index;
        let around = enclosing_types(self.context.resolver.scope, call);
        let Some(class) = around
            .into_iter()
            .find(|class| class == &found.declaring || index.is_subtype(class, &found.declaring))
        else {
            return;
        };
        if own == Some(class.as_str()) {
            return;
        }
        let name = found.method.name.clone();
        match self.methods.iter_mut().find(|(known, _)| *known == class) {
            Some((_, names)) if !names.contains(&name) => names.push(name),
            Some(_) => {}
            None => self.methods.push((class, vec![name])),
        }
    }

    fn scan(&mut self, node: Node<'t>, own: Option<&str>) {
        match node.kind() {
            "identifier" => return self.identifier(node),
            "this" | "super" => {
                let field_part = parent(node).is_some_and(|holder| {
                    holder.kind() == "field_access" && holder.child_by_field_name("field") == Some(node)
                });
                let delegation = parent(node).is_some_and(|holder| holder.kind() == "explicit_constructor_invocation");
                let unqualified = node.kind() == "this"
                    || parent(node).is_some_and(|holder| holder.child_by_field_name("object") == Some(node));
                if !field_part && !delegation && unqualified {
                    self.own(node, if node.kind() == "this" { "this" } else { "super" });
                }
                return;
            }
            "field_access" => {
                let object = node.child_by_field_name("object");
                let field = node
                    .child_by_field_name("field")
                    .filter(|field| field.kind() == "identifier");
                if let (Some(object), Some(field)) = (object, field) {
                    if object.kind() == "this" {
                        let name = self.context.text(field).to_string();
                        return self.field(node, &name);
                    }
                }
            }
            "method_invocation" if node.child_by_field_name("object").is_none() => self.bare_call(node, own),
            _ => {}
        }
        for child in children(node) {
            self.scan(child, own);
        }
    }
}

/// Where the declarator of a field the class body declares starts.
fn field_declarator(context: &Context, class: Node, name: &str) -> Option<usize> {
    let body = super::super::classes::scan_root(class);
    let body = if body.kind() == "class_body" {
        body
    } else {
        class.child_by_field_name("body")?
    };
    children(body)
        .into_iter()
        .filter(|member| member.kind() == "field_declaration")
        .flat_map(children)
        .find_map(|part| {
            let named = part.kind() == "variable_declarator"
                && part
                    .child_by_field_name("name")
                    .is_some_and(|written| context.text(written) == name);
            named.then(|| part.start_byte())
        })
}

/// The type javac gives a local variable or parameter, as written or, for `var`, as inferred.
pub fn variable_type(context: &Context, usage: Node) -> Option<Written> {
    if usage.kind() != "identifier" {
        return None;
    }
    let scopes = context.scopes();
    let Some(Found::Local(declared)) = declaration(context.resolver, scopes, usage, context.text(usage)) else {
        return None;
    };
    local_type(context, declared, usage)
}

fn local_type(context: &Context, declared: Node, usage: Node) -> Option<Written> {
    let scope = enclosing_type(context.file, context.resolver.scope, usage).unwrap_or_default();
    let (holder, extra) = match declared.kind() {
        "variable_declarator" => (parent(declared)?, declared.child_by_field_name("dimensions")),
        "formal_parameter" | "catch_formal_parameter" | "enhanced_for_statement" | "resource" => {
            (declared, declared.child_by_field_name("dimensions"))
        }
        "spread_parameter" => {
            let element = children(declared)
                .into_iter()
                .find(|part| part.kind() != "modifiers" && part.is_named())?;
            return written(context, element).map(|kind| Written::array(kind));
        }
        "instanceof_expression" => {
            return declared
                .child_by_field_name("right")
                .and_then(|kind| written(context, kind));
        }
        "type_pattern" | "record_pattern_component" => {
            return declared
                .named_child(0)
                .filter(|kind| kind.kind() != "identifier")
                .and_then(|kind| written(context, kind));
        }
        _ => {
            let kind = crate::java::javac::locals::kind(context.resolver, declared, usage, context.text(usage))?;
            return (!kind.open() || matches!(kind, Type::Variable(_)))
                .then(|| from_type_at(context, &kind, &scope, Some(usage)));
        }
    };
    let written_type = holder.child_by_field_name("type")?;
    if written_type.kind() == "catch_type" && children(written_type).iter().any(|part| part.kind() == "|") {
        return None;
    }
    let written_type = if written_type.kind() == "catch_type" {
        written_type.named_child(0)?
    } else {
        written_type
    };
    if context.text(written_type) == "var" {
        let value = declared
            .child_by_field_name("value")
            .map(crate::java::types::expr::unwrap);
        let anonymous = value.is_some_and(|value| {
            value.kind() == "object_creation_expression"
                && children(value).iter().any(|part| part.kind() == "class_body")
        });
        if anonymous || value.is_some_and(|value| matches!(value.kind(), "ternary_expression" | "switch_expression")) {
            return None;
        }
        let kind = crate::java::javac::locals::kind(context.resolver, declared, usage, context.text(usage))?;
        return (!kind.open() || matches!(kind, Type::Variable(_)))
            .then(|| from_type_at(context, &kind, &scope, Some(usage)));
    }
    let mut kind = written(context, written_type)?;
    for _ in extra
        .map(children)
        .unwrap_or_default()
        .iter()
        .filter(|part| part.kind() == "[")
    {
        kind = Written::array(kind);
    }
    Some(kind)
}

/// Reports what the lambda or class `tree` closes over; `function` is the `@Immutable` interface it implements.
pub fn closed_types(context: &Context, tree: Node, function: &str, _unused: &[String]) {
    let lambda = tree.kind() == "lambda_expression";
    let own = if lambda {
        None
    } else {
        super::super::classes::declaration_name(context, tree)
    };
    let containers = own
        .as_deref()
        .map(|class| container_parameters(context, class))
        .unwrap_or_default();
    let mut scan = Scan {
        context,
        tree,
        scopes: context.scopes(),
        closed: Vec::new(),
        methods: Vec::new(),
        unsure: false,
    };
    let root = if lambda {
        tree
    } else {
        super::super::classes::scan_root(tree)
    };
    let own_name = if lambda {
        Some(function.to_string())
    } else {
        own.clone()
    };
    scan.scan(root, own_name.as_deref());
    if scan.unsure {
        return context.hand_back(NAME, tree);
    }
    let simple = super::super::super::hierarchy::simple_name(function);
    let reason = format!(
        "This {} implements @Immutable interface '{simple}'",
        if lambda { "lambda" } else { "anonymous class" }
    );
    let at = if lambda {
        tree.start_byte()
    } else {
        super::super::classes::keyword(tree)
    };
    let mut found = Vec::new();
    for closed in &scan.closed {
        let (name, why) = match closed {
            Closed::Local(declared, name, usage) => {
                let Some(kind) = local_type(context, *declared, *usage) else {
                    return context.hand_back(NAME, tree);
                };
                (
                    name.clone(),
                    thread_safe(context, false, &containers, &kind, &mut Vec::new()),
                )
            }
            Closed::Field(owner, name) => (
                name.clone(),
                index_field_quiet(context, &[NAME], owner, name, &containers),
            ),
            Closed::Own(class, word) => (word.to_string(), own_field(context, class, word, &containers)),
        };
        if let Some(why) = why {
            found.push(format!(
                "{reason}, but closes over '{name}', which is not @Immutable because {}",
                why.join(", ")
            ));
        }
    }
    for (class, methods) in &scan.methods {
        if !type_or_super_immutable(context, class) {
            let simple = super::super::super::hierarchy::simple_name(class);
            let simple = if simple.is_empty() || simple.chars().all(|part| part.is_ascii_digit()) {
                ""
            } else {
                simple
            };
            found.push(format!(
                "{reason}, but accesses instance method(s) '{}' on '{simple}' which is not @Immutable.",
                methods.join(", ")
            ));
        }
    }
    for message in found {
        context.report_always(NAME, at, &message);
    }
}

/// `isFieldImmutable` for the `this` or `super` javac keeps as a final field of the class.
fn own_field(context: &Context, class: &str, word: &str, containers: &[String]) -> Option<Vec<String>> {
    let index = context.resolver.index;
    let info = index.get(class)?;
    let kind = if word == "this" {
        super::super::classes::own_type(info)
    } else {
        let parent = info.superclass.as_deref().unwrap_or(crate::java::types::model::OBJECT);
        info.generic_supers
            .iter()
            .find(|kind| kind.name() == parent)
            .cloned()
            .unwrap_or_else(|| Type::class(parent))
    };
    let shown = super::super::written::from_type(context, &kind, class);
    let why = thread_safe(context, true, containers, &shown, &mut Vec::new())?;
    Some(plus(
        why,
        format!(
            "'{}' has field '{word}' of type '{}'",
            pretty(context, class),
            super::super::written::text(&shown)
        ),
    ))
}
