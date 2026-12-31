//! Values as SpotBugs numbers them in one method: a local variable holds the value it was given, a cast keeps it,
//! a field read twice from the same object gives the same value until that field is stored or a monitor is
//! entered, and values that meet after branches become a new one. Each value remembers where it came from and the
//! type SpotBugs sees for it.
use super::super::Context;
use super::calls::known::Known;
use super::kinds::{self, Kind};
use crate::java::types::model::Type;
use std::rc::Rc;
use tree_sitter::Node;

pub const BOOLEAN: &str = "java.lang.Boolean";
pub const STRING: &str = "java.lang.String";

/// What a field read says of a comparison: a final field of a boxed type is the only value SpotBugs notes.
#[derive(Clone, Copy, PartialEq)]
pub enum Kept {
    No,
    /// Final and declared with a boxed type.
    Final,
    /// Static too.
    Constant,
}

#[derive(Clone, PartialEq)]
pub enum Origin {
    Plain,
    Null,
    /// A field read: its name, the binary name of the class that declares it, and how it is kept.
    Field(String, String, Kept),
    /// The result of a call, named as SpotBugs names the called method.
    Call(String),
    /// `Boolean.valueOf(boolean)` of another value, as javac boxes.
    Boxed(u32),
    /// `booleanValue()` of a `Boolean` value, as javac unboxes: SpotBugs names the local that held the object.
    Unboxed(u32),
    /// A string literal: SpotBugs treats it apart from other `String` values where values meet.
    Literal,
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub enum Note {
    Local(String),
    Named(String),
    Field(String, String),
    Method(String),
}

#[derive(Clone)]
pub struct Local {
    pub name: Rc<str>,
    pub value: u32,
    pub kind: Option<Rc<Type>>,
    pub declared: Option<Rc<Type>>,
    /// Its type arguments are lost: a parameter javac adds or writes for a lambda.
    pub bare: bool,
    /// The type arguments that came with its value.
    pub known: Known,
}

#[derive(Clone, Default)]
pub struct Env {
    pub locals: Vec<Local>,
    /// Field reads still known: object value (none for a static field), declaring class, name, value.
    pub loads: Vec<(Option<u32>, String, String, u32)>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Frame {
    Method,
    /// A lambda body: locals of the code around arrive as its first parameters.
    Lambda(usize),
    /// A member of an anonymous or local class: locals of the code around are its `val$` fields.
    Captured,
}

pub struct Walk<'c, 'a> {
    pub context: &'c Context<'a>,
    pub origins: Vec<Origin>,
    pub env: Env,
    pub frame: Frame,
    pub wanted: &'c std::collections::HashSet<usize>,
    pub found: Vec<(Node<'a>, Vec<Note>, Hit)>,
    /// The kind of each string value that is not plain.
    pub kinds: std::collections::HashMap<u32, Kind>,
    /// Values typed as strings for `==` that hold something else on other ways.
    pub mixed: std::collections::HashSet<u32>,
    /// How many loops around are walked to see what a pass leaves.
    pub settling: usize,
    /// The code walked is a public or protected method's: SpotBugs is surer about its parameters.
    pub public: bool,
    /// Calls of `equals`: the call and the types of the two values it compares.
    pub equals: Vec<(Node<'a>, Option<Type>, Option<Type>)>,
    /// The `equals` and collection calls to report.
    pub calls: Vec<super::calls::Found<'a>>,
}

/// What a reported comparison is.
#[derive(Clone)]
pub enum Hit {
    Boolean,
    /// Two strings: the pattern and priority.
    Strings(&'static str, u8),
    /// A boxed value: the left side's type.
    Boxed(Type),
    /// A boxed value and a constant of a boxed type: the left side's type.
    Constant(Type),
    /// Unrelated types: the priority, the right and the left side's type.
    Unrelated(u8, Type, Type),
}

pub type Value = (u32, Option<Type>);

impl Walk<'_, '_> {
    pub fn fresh(&mut self, origin: Origin) -> u32 {
        self.origins.push(origin);
        (self.origins.len() - 1) as u32
    }

    pub fn plain(&mut self, kind: Option<Type>) -> Value {
        (self.fresh(Origin::Plain), kind)
    }

    /// A parameter of the method: a `String` one is a parameter string.
    pub fn parameter(&mut self, kind: Option<Type>) -> Value {
        let parameter = kinds::is_string(kind.as_ref()).then_some(Kind::Parameter);
        (self.kinded(Origin::Plain, parameter), kind)
    }

    pub fn declare(&mut self, name: &str, value: Value, declared: Option<Type>) {
        self.env.locals.push(Local {
            name: name.into(),
            value: value.0,
            kind: value.1.map(Rc::new),
            declared: declared.map(Rc::new),
            bare: false,
            known: Known::Nothing,
        });
    }

    /// Says what is known of the type arguments of the value a local was just given.
    pub fn holds(&mut self, name: &str, known: Known) {
        if let Some(local) = self.env.locals.iter_mut().rev().find(|local| &*local.name == name) {
            local.known = known;
        }
    }

    pub fn set_local(&mut self, name: &str, value: Value) {
        match self.env.locals.iter_mut().rev().find(|local| &*local.name == name) {
            Some(local) => {
                (local.value, local.kind) = (value.0, value.1.map(Rc::new));
                local.known = Known::Nothing;
            }
            None => self.declare(name, value, None),
        }
    }

    /// Values meeting after two paths: what differs becomes a new value, typed as declared when the types differ.
    pub fn merge(&mut self, other: Env) {
        let mut locals = std::mem::take(&mut self.env.locals);
        locals.truncate(other.locals.len());
        for (mine, theirs) in locals.iter_mut().zip(other.locals) {
            if mine.value == theirs.value {
                continue;
            }
            let known = |kind: &Option<Rc<Type>>| kind.clone().filter(|kind| **kind != Type::Null);
            let origins = &self.origins;
            let text = |local: &Local| {
                local.kind.as_ref().is_some_and(|kind| kind.name() == STRING)
                    && origins[local.value as usize] != Origin::Literal
            };
            let string = text(mine) || text(&theirs);
            let kind = self.met(mine.value, theirs.value);
            let held = |local: &Local| (local.value, local.kind.as_deref().cloned());
            let mixed = self.mixes(&held(mine), &held(&theirs));
            mine.value = self.met_field(&held(mine), &held(&theirs));
            if mixed {
                self.mixed.insert(mine.value);
            }
            mine.known = std::mem::take(&mut mine.known).met(theirs.known);
            if let Some(kind) = kind {
                self.kinds.insert(mine.value, kind);
            }
            mine.kind = match (known(&mine.kind), known(&theirs.kind)) {
                _ if string => Some(Rc::new(Type::class(STRING))),
                (Some(one), Some(two)) if one.name() == two.name() => Some(one),
                (Some(one), Some(two)) => match (&*one, &*two) {
                    (Type::Class(first, _), Type::Class(second, _)) => {
                        super::pairs::common_superclass(self.context, first, second)
                            .map(|name| Rc::new(Type::class(&name)))
                            .or_else(|| mine.declared.clone())
                    }
                    _ => mine.declared.clone(),
                },
                (Some(one), None) | (None, Some(one)) => Some(one),
                _ => mine.declared.clone(),
            };
        }
        self.env.locals = locals;
        self.env.loads.retain(|load| other.loads.contains(load));
    }

    /// Whether one of two values that meet is a string and the other, unless it is `null`, is not.
    pub fn mixes(&self, first: &Value, second: &Value) -> bool {
        let known = |value: &Value| value.1.clone().filter(|kind| *kind != Type::Null);
        let apart = matches!((known(first), known(second)), (Some(one), Some(two))
            if (one.name() == STRING) != (two.name() == STRING));
        apart || self.mixed.contains(&first.0) || self.mixed.contains(&second.0)
    }

    /// The value two values make where they meet: two final fields of a boxed type other than `Boolean` make the second
    /// one, one that meets `null` stays, anything else makes a plain one.
    pub fn met_field(&mut self, first: &Value, second: &Value) -> u32 {
        let kept = |(value, kind): &Value| {
            let boxed = kind
                .as_ref()
                .is_some_and(|kind| super::pairs::BOXES.contains(&kind.name().as_str()));
            boxed
                && matches!(
                    self.origins[*value as usize],
                    Origin::Field(_, _, Kept::Final | Kept::Constant)
                )
        };
        let null = |(value, _): &Value| self.origins[*value as usize] == Origin::Null;
        let chosen = match (kept(first), kept(second)) {
            (_, true) if kept(first) || null(first) => Some(second.0),
            (true, _) if null(second) => Some(first.0),
            _ => None,
        };
        let origin = chosen.map_or(Origin::Plain, |chosen| self.origins[chosen as usize].clone());
        self.fresh(origin)
    }

    /// The kind of the value two values make where they meet.
    pub fn met(&self, first: u32, second: u32) -> Option<Kind> {
        let null = |value: u32| self.origins[value as usize] == Origin::Null;
        kinds::merge(
            self.kinds.get(&first).copied(),
            null(first),
            self.kinds.get(&second).copied(),
            null(second),
        )
    }

    /// A new value of a kind.
    pub fn kinded(&mut self, origin: Origin, kind: Option<Kind>) -> u32 {
        let value = self.fresh(origin);
        if let Some(kind) = kind {
            self.kinds.insert(value, kind);
        }
        value
    }

    /// The type a value of a declared type has when javac boxes a primitive into it, or unboxes a `Boolean`.
    pub fn boxed(&mut self, value: Value, target: Option<&Type>) -> Value {
        let primitive = matches!(value.1, Some(Type::Primitive("boolean")));
        if primitive && target.is_some_and(Type::is_class_or_variable) {
            return (self.fresh(Origin::Boxed(value.0)), Some(Type::class(BOOLEAN)));
        }
        if let (Some(Type::Primitive(name)), Some(Type::Class(..) | Type::Variable(_))) = (&value.1, target)
            && let Some(boxed) = target
                .map(Type::name)
                .and_then(|target| super::pairs::BOXES.iter().copied().find(|known| **known == target))
                .or(box_of(name))
        {
            let name = super::pairs::unboxed(boxed).unwrap_or(name);
            let short = boxed.trim_start_matches("java.lang.");
            return (
                self.fresh(Origin::Call(format!("{short}.valueOf({name})"))),
                Some(Type::class(boxed)),
            );
        }
        let object = matches!(&value.1, Some(Type::Class(name, _)) if name == BOOLEAN);
        if object && matches!(target, Some(Type::Primitive("boolean"))) {
            return (self.fresh(Origin::Unboxed(value.0)), Some(Type::Primitive("boolean")));
        }
        if let (Some(Type::Primitive(_)), Some(Type::Primitive(_))) = (&value.1, target) {
            return (value.0, target.cloned());
        }
        value
    }

    pub fn field(
        &mut self,
        object: Option<u32>,
        declaring: &str,
        field: &crate::java::types::model::Field,
        kind: Option<Type>,
    ) -> Value {
        use crate::java::types::model::flag;
        let object = object.filter(|_| field.flags & flag::STATIC == 0);
        let binary = super::super::names::binary(self.context, declaring);
        let known = self
            .env
            .loads
            .iter()
            .find(|load| load.0 == object && load.1 == binary && load.2 == field.name);
        if let Some(load) = known {
            return (load.3, kind);
        }
        let held = field.kind.name();
        let boxed = held == BOOLEAN || super::pairs::BOXES.contains(&held.as_str());
        let kept = match (field.flags & flag::FINAL != 0 && boxed, field.flags & flag::STATIC != 0) {
            (true, true) => Kept::Constant,
            (true, false) => Kept::Final,
            _ => Kept::No,
        };
        let origin = if kept != Kept::No && self.null_constant(declaring, &field.name) {
            Origin::Null
        } else {
            Origin::Field(field.name.clone(), binary.clone(), kept)
        };
        let value = self.kinded(origin, kinds::of_field(field));
        self.env.loads.push((object, binary, field.name.clone(), value));
        (value, kind)
    }

    fn null_constant(&self, declaring: &str, name: &str) -> bool {
        self.context
            .project
            .null_finals
            .contains(&(declaring.to_string(), name.to_string()))
    }

    pub fn captured(&mut self, name: &str, kind: Option<Type>, at: Node) -> Value {
        match self.frame {
            Frame::Lambda(count) => {
                let parameter = kinds::is_string(kind.as_ref()).then_some(Kind::Parameter);
                let value = self.kinded(Origin::Plain, parameter);
                let shared = kind.clone().map(Rc::new);
                let at = count.min(self.env.locals.len());
                self.env.locals.insert(
                    at,
                    Local {
                        name: name.into(),
                        value,
                        kind: shared.clone(),
                        declared: shared,
                        bare: true,
                        known: Known::Nothing,
                    },
                );
                self.frame = Frame::Lambda(at + 1);
                (value, kind)
            }
            Frame::Captured => {
                let class = crate::java::types::scope::enclosing_types(self.context.resolver.scope, at)
                    .into_iter()
                    .next()
                    .unwrap_or_default();
                let binary = super::super::names::binary(self.context, &class);
                let field = format!("val${name}");
                let known = self
                    .env
                    .loads
                    .iter()
                    .find(|load| load.0 == Some(0) && load.1 == binary && load.2 == field);
                if let Some(load) = known {
                    return (load.3, kind);
                }
                let boxed = kind.as_ref().map_or_default(Type::name);
                let final_box = boxed == BOOLEAN || super::pairs::BOXES.contains(&boxed.as_str());
                let kept = if final_box { Kept::Final } else { Kept::No };
                let fixed = kinds::is_string(kind.as_ref()).then_some(Kind::Static);
                let value = self.kinded(Origin::Field(field.clone(), binary.clone(), kept), fixed);
                self.env.loads.push((Some(0), binary, field, value));
                (value, kind)
            }
            Frame::Method => {
                let value = self.plain(kind.clone());
                self.declare(name, value.clone(), kind);
                value
            }
        }
    }
}

/// The class javac boxes a primitive other than `boolean` into.
pub fn box_of(primitive: &str) -> Option<&'static str> {
    Some(match primitive {
        "int" => "java.lang.Integer",
        "long" => "java.lang.Long",
        "short" => "java.lang.Short",
        "byte" => "java.lang.Byte",
        "char" => "java.lang.Character",
        "float" => "java.lang.Float",
        "double" => "java.lang.Double",
        _ => return None,
    })
}
