//! Port of PMD's `UseDiamondOperator`: type arguments of a constructor call that inference would find.
use super::context::lambdas::returned_from;
use super::context::place::{Kind, Place};
use super::context::relations::Types;
use crate::java::pmd::coded::ctx::{Ctx, Hit};
use crate::java::pmd::coded::hit;
use crate::java::types::expr::Call;
use crate::java::types::model::{Bindings, ClassInfo, Type};
use tree_sitter::Node;

/// A longer argument list is not shown in the message.
const SHOWN_ARGUMENTS: usize = 25;

struct Creation<'x, 'c, 'm, 'a, 't> {
    types: &'x Types<'c, 'm, 'a, 't>,
    node: u32,
    source: Node<'t>,
    /// The type as it is written.
    written: Type,
    info: &'x ClassInfo,
    call: Call,
}

impl Creation<'_, '_, '_, '_, '_> {
    /// Notes what `kind` tells about the type parameters that `pattern` names.
    fn learn(&self, pattern: &Type, kind: &Type, found: &mut Bindings) {
        match (pattern, kind) {
            (Type::Variable(name), _) if self.info.type_parameters.iter().any(|(own, _)| own == name) => {
                let is_plain = |kind: &Type| !matches!(kind, Type::Wildcard | Type::Null);
                let kind = match kind {
                    Type::Bounded(_, bound) => bound,
                    other => other,
                };
                if is_plain(kind) {
                    found.entry(name.clone()).or_insert_with(|| kind.clone().boxed());
                }
            }
            (Type::Class(name, parts), Type::Class(..)) => {
                let given = self.types.reader.index.declared_arguments_as(kind, name);
                for (part, given) in parts.iter().zip(given.unwrap_or_default()) {
                    self.learn(part, &given, found);
                }
            }
            (Type::Bounded(_, part), _) => self.learn(part, kind, found),
            (Type::Array(part), Type::Array(element)) => self.learn(part, element, found),
            _ => {}
        }
    }

    /// The type of the creation with a diamond, from the type its place wants and its arguments.
    fn inferred(&self, wanted: Option<&Type>) -> Type {
        let mut found = Bindings::default();
        let own = self.info.type_parameters.iter();
        let own = own.map(|(name, _)| Type::Variable(name.clone())).collect();
        let made = Type::Class(self.info.name.clone(), own);
        if let Some(wanted @ Type::Class(name, _)) = wanted {
            let parts = self.types.reader.index.declared_arguments_as(&made, name);
            let seen = Type::Class(name.clone(), parts.unwrap_or_default());
            self.learn(&seen, wanted, &mut found);
        }
        let arguments = self.types.ctx.arguments(self.node);
        for (formal, argument) in self.call.method.generic_parameters.iter().zip(arguments) {
            if let Some(kind) = self.types.of(argument) {
                self.learn(formal, &kind, &mut found);
            }
        }
        for (name, bound) in &self.info.type_parameters {
            found.entry(name.clone()).or_insert_with(|| bound.clone());
        }
        made.substitute(&found)
    }

    /// Whether an argument is a raw value of a generic class: the creation is then raw with a diamond too.
    fn takes_raw(&self) -> bool {
        let formals = self.call.method.generic_parameters.iter();
        let mut pairs = formals.zip(self.types.ctx.arguments(self.node));
        pairs.any(|(formal, argument)| {
            let is_filled = matches!(formal, Type::Class(_, parts) if !parts.is_empty());
            is_filled && self.types.of(argument).is_some_and(|kind| self.types.is_raw(&kind))
        })
    }

    /// Whether the value is dropped by a lambda that an argument of a call makes: PMD then asks what the call gives.
    fn is_dropped_in_argument(&self) -> bool {
        let mut at = returned_from(self.types, self.node);
        while let Some(value) = at {
            let place = Place::of(self.types, value);
            if place.kind != Kind::Invocation {
                return place.kind == Kind::Missing && Some(value) != returned_from(self.types, self.node);
            }
            let list = self.types.ctx.parent(value);
            at = list.and_then(|list| self.types.ctx.parent(list));
        }
        false
    }

    fn is_inferable(&self) -> bool {
        let place = Place::of(self.types, self.node);
        if place.kind == Kind::Missing {
            return false;
        }
        if place.target == Some(Type::Primitive("void")) {
            return self.is_dropped_in_argument();
        }
        if self.takes_raw() {
            let is_anonymous = self.types.ctx.kid(self.node, "AnonymousClassDeclaration").is_some();
            return !is_anonymous && place.accepts(self.types, self.node, &Type::class(&self.info.name));
        }
        let wants = matches!(place.kind, Kind::Assignment | Kind::Invocation);
        if self.types.ctx.kid(self.node, "AnonymousClassDeclaration").is_some() {
            let wanted = self.types.reader.expected(self.source).filter(|_| wants);
            return self.inferred(wanted.as_ref()) == self.written;
        }
        wants || place.accepts(self.types, self.node, &self.inferred(None))
    }
}

fn read<'x, 'c, 'm, 'a, 't>(types: &'x Types<'c, 'm, 'a, 't>, node: u32) -> Option<Creation<'x, 'c, 'm, 'a, 't>> {
    let source = types.source(node)?;
    let is_inner = types.ctx.nth(node, 0) != type_of(types.ctx, node);
    let named = type_of(types.ctx, node).and_then(|kind| types.written(kind));
    let written = if is_inner { types.of(node) } else { named }?;
    let info = types.reader.index.get(&written.name())?;
    let call = types.ctx.machine.resolver.resolve_constructor(source)?;
    (!info.type_parameters.is_empty()).then_some(Creation {
        types,
        node,
        source,
        written,
        info,
        call,
    })
}

fn type_of(ctx: &Ctx, call: u32) -> Option<u32> {
    ctx.kid(call, "ClassType")
}

fn write_type(ctx: &Ctx, kind: u32, out: &mut String) {
    let qualifier = ctx.kid(kind, "ClassType");
    if let Some(qualifier) = qualifier {
        write_type(ctx, qualifier, out);
        out.push('.');
    } else if ctx.flag(kind, "FullyQualified") {
        out.push_str(&ctx.text(kind, "PackageQualifier"));
        out.push('.');
    }
    out.push_str(&ctx.text(kind, "SimpleName"));
}

fn with_diamond(ctx: &Ctx, call: u32, kind: u32) -> String {
    let mut out = "new ".to_string();
    write_type(ctx, kind, &mut out);
    out.push_str("<>");
    let list = ctx.kid(call, "ArgumentList").filter(|list| !ctx.kids(*list).is_empty());
    let written = list.map_or("()", |list| ctx.source_text(list));
    let is_short = written.encode_utf16().count() <= SHOWN_ARGUMENTS && !written.contains('\n');
    out.push_str(if is_short { written } else { "(...)" });
    out
}

pub fn use_diamond_operator(ctx: &Ctx, out: &mut Vec<Hit>) {
    let types = std::cell::OnceCell::new();
    for call in ctx.all_of(&["ConstructorCall"]) {
        let Some(kind) = type_of(ctx, call) else { continue };
        if ctx.kid(call, "TypeArguments").is_some() {
            continue;
        }
        let written = ctx.kid(kind, "TypeArguments");
        if written.is_some_and(|written| ctx.kids(written).is_empty()) {
            continue;
        }
        let types = types.get_or_init(|| Types::new(ctx));
        if !read(types, call).is_some_and(|creation| creation.is_inferable()) {
            continue;
        }
        let what = if written.is_some() {
            "Explicit type arguments can be replaced by a diamond"
        } else {
            "Raw type use may be avoided by using a diamond"
        };
        out.push(Hit {
            args: vec![with_diamond(ctx, call, kind)],
            message: Some(format!("{what}: `{{0}}`")),
            ..hit(written.unwrap_or(kind))
        });
    }
}
