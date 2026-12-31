//! PMD's `TypeOps` and `TypeConversion` on types as they are written: type variables, wildcards and type arguments
//! are kept.
use crate::java::pmd::coded::ctx::Ctx;
use crate::java::types::expr::widens;
use crate::java::types::model::{OBJECT, Type};
use crate::java::types::scope::Resolver;
use std::cell::Cell;
use tree_sitter::Node;

/// Types can name each other without end: `class C implements N<N<? super C>>`. PMD overflows its stack on those.
const DEEPEST: u32 = 40;
const MOST_STEPS: u32 = 4000;

/// How a value of one type becomes one of another.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
pub enum Fit {
    Never,
    /// Only by an unchecked conversion.
    Unchecked,
    Subtype,
}

pub struct Types<'c, 'm, 'a, 't> {
    pub ctx: &'c Ctx<'m, 'a, 't>,
    pub reader: Resolver<'a>,
    /// How deep the comparison of two types is, and how many steps it has taken.
    comparing: Cell<(u32, u32)>,
}

fn subtype_if(holds: bool) -> Fit {
    if holds { Fit::Subtype } else { Fit::Never }
}

pub fn unbox(kind: &Type) -> Type {
    kind.clone().unboxed_or_same()
}

pub fn is_primitive(kind: &Type) -> bool {
    matches!(kind, Type::Primitive(_))
}

pub fn is_boxed(kind: &Type) -> bool {
    !is_primitive(kind) && is_primitive(&unbox(kind))
}

pub fn is_numeric(kind: &Type) -> bool {
    matches!(kind, Type::Primitive(name) if !matches!(*name, "boolean" | "void"))
}

/// PMD's `binaryNumericPromotion`.
pub fn promoted(one: &Type, other: &Type) -> Option<Type> {
    let (one, other) = (unbox(one), unbox(other));
    let wide = ["double", "float", "long"].map(Type::Primitive);
    let wide = wide.into_iter().find(|wide| one == *wide || other == *wide);
    wide.or_else(|| (is_numeric(&one) && is_numeric(&other)).then_some(Type::Primitive("int")))
}

impl<'c, 'm, 'a, 't> Types<'c, 'm, 'a, 't> {
    pub fn new(ctx: &'c Ctx<'m, 'a, 't>) -> Self {
        let reader = ctx.machine.resolver.linting();
        let comparing = Cell::default();
        Types { ctx, reader, comparing }
    }

    pub fn source(&self, id: u32) -> Option<Node<'t>> {
        self.ctx.tree.nodes[id as usize].source
    }

    pub fn of(&self, expression: u32) -> Option<Type> {
        let source = self.source(expression)?;
        let is_operand = |kind| {
            self.ctx
                .parent(expression)
                .is_some_and(|parent| self.ctx.is(parent, kind))
        };
        if self.ctx.is(expression, "SwitchExpression") && is_operand("CastExpression") {
            return self.reader.common_result(source);
        }
        let call = self.ctx.is(expression, "MethodCall").then_some(source);
        call.and_then(|call| self.erased_result(call))
            .or_else(|| self.reader.type_of(source))
    }

    /// The erased result of a call that fills a type variable with one of a raw bound: `Enum.valueOf(kind, name)`
    /// gives an `Enum` where `kind` is a `Class<E>` and `E` extends a raw `Enum`.
    fn erased_result(&self, call: Node) -> Option<Type> {
        let resolved = self.ctx.machine.resolver.resolve_call(call)?;
        let method = &resolved.method;
        if method.type_parameters.is_empty() {
            return None;
        }
        let filled = self.reader.call_map(&resolved, call, true);
        let is_unchecked = |(name, bound): (&String, &Type)| {
            let given = filled.get(name).filter(|given| matches!(given, Type::Variable(_)));
            let any = Type::Class(bound.name(), vec![Type::Wildcard]);
            self.is_raw(bound) && given.is_some_and(|given| self.fit(call, given, &any) == Fit::Unchecked)
        };
        let mut bounds = method.type_parameters.iter().zip(&method.type_bounds);
        bounds.any(is_unchecked).then(|| method.returns.clone())
    }

    pub fn written(&self, node: u32) -> Option<Type> {
        self.reader.generic_type_node(self.source(node)?)
    }

    /// A class that neither the sources nor the class path hold.
    pub fn is_unresolved(&self, kind: &Type) -> bool {
        let unknown = |name: &str| !name.contains('&') && self.reader.index.get(name).is_none();
        matches!(kind, Type::Class(name, _) if unknown(name))
    }

    pub fn is_raw(&self, kind: &Type) -> bool {
        matches!(kind, Type::Class(name, given) if given.is_empty() && self.reader.index.generic(name))
    }

    pub fn is_subtype(&self, at: Node, from: &Type, to: &Type) -> bool {
        self.fit(at, from, to) == Fit::Subtype
    }

    /// PMD's `isConvertibleUsingBoxing`.
    pub fn converts(&self, at: Node, from: &Type, to: &Type) -> bool {
        match (is_primitive(from), is_primitive(to)) {
            (one, other) if one == other => self.is_subtype(at, from, to),
            (true, _) => self.fit(at, &from.clone().boxed(), to) != Fit::Never,
            _ => self.fit(at, &unbox(from), to) != Fit::Never,
        }
    }

    /// PMD's `isConvertibleInCastContext`.
    pub fn casts(&self, at: Node, from: &Type, to: &Type) -> bool {
        match (is_primitive(from), is_primitive(to)) {
            (true, false) => self.is_subtype(at, &from.clone().boxed(), to),
            (false, true) => self.is_subtype(at, from, &to.clone().boxed()),
            _ => self.is_subtype(at, from, to),
        }
    }

    pub fn fit(&self, at: Node, from: &Type, to: &Type) -> Fit {
        let (depth, steps) = self.comparing.get();
        if depth >= DEEPEST || steps >= MOST_STEPS {
            return Fit::Never;
        }
        self.comparing.set((depth + 1, steps + 1));
        let fit = self.compared(at, from, to);
        let steps = if depth == 0 { 0 } else { self.comparing.get().1 };
        self.comparing.set((depth, steps));
        fit
    }

    fn compared(&self, at: Node, from: &Type, to: &Type) -> Fit {
        if from == to {
            return Fit::Subtype;
        }
        match (from, to) {
            (Type::Primitive(one), Type::Primitive(other)) => subtype_if(widens(one, other)),
            (Type::Primitive(_), _) | (_, Type::Primitive(_)) => Fit::Never,
            (_, Type::Class(name, _)) if name == OBJECT => Fit::Subtype,
            (Type::Null, _) => Fit::Subtype,
            (_, Type::Bounded(true, lower)) => self.fit(at, from, lower),
            (Type::Bounded(false, upper), _) => self.fit(at, upper, to),
            (Type::Variable(name), _) => {
                let bounds = self.reader.written_bounds(at, name).unwrap_or_default();
                let fits = bounds.iter().map(|bound| self.fit(at, bound, to));
                fits.fold(Fit::Never, |best, fit| if fit > best { fit } else { best })
            }
            (Type::Array(one), Type::Array(other)) => self.fit(at, one, other),
            (Type::Array(_), Type::Class(name, _)) => {
                subtype_if(matches!(name.as_str(), "java.lang.Cloneable" | "java.io.Serializable"))
            }
            (Type::Class(name, _), Type::Class(wanted, given)) => {
                if self.is_unresolved(from) {
                    return subtype_if(name != wanted || given.is_empty());
                }
                if !self.reader.index.is_subtype(name, wanted) {
                    return Fit::Never;
                }
                self.arguments_fit(at, from, (wanted, given))
            }
            _ => Fit::Never,
        }
    }

    fn arguments_fit(&self, at: Node, from: &Type, (wanted, given): (&str, &[Type])) -> Fit {
        let captured = self.reader.captured(from);
        let own = self.reader.index.declared_arguments_as(&captured, wanted);
        let own = own.filter(|_| !self.is_raw(from)).unwrap_or_default();
        if given.is_empty() {
            return Fit::Subtype;
        }
        if own.is_empty() {
            return Fit::Unchecked;
        }
        let fits = given
            .iter()
            .zip(&own)
            .map(|(wanted, own)| self.contains(at, wanted, own));
        fits.fold(Fit::Subtype, |worst, fit| if fit < worst { fit } else { worst })
    }

    /// PMD's `typeArgContains`.
    fn contains(&self, at: Node, wanted: &Type, own: &Type) -> Fit {
        match (wanted, own) {
            (Type::Wildcard, _) => Fit::Subtype,
            _ if wanted == own => Fit::Subtype,
            (Type::Bounded(false, upper), _) => self.fit(at, own, upper),
            (Type::Bounded(true, lower), Type::Bounded(true, own)) => self.fit(at, lower, own),
            (Type::Bounded(true, _), Type::Bounded(false, _) | Type::Wildcard) => Fit::Never,
            (Type::Bounded(true, lower), _) => self.fit(at, lower, own),
            _ => Fit::Never,
        }
    }
}
