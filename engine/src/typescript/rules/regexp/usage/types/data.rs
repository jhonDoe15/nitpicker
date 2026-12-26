//! The type data of the plugin's type tracker (`lib/utils/type-tracker/type-data`): the kinds a value can have, read
//! lazily as the plugin reads them, so that a type asked about later sees what the tracker knows by then.
use super::tables::{Builtin, Statics};
use crate::typescript::rules::support::view::Node;
use std::cell::Cell;
use std::rc::Rc;

/// What a type is asked through: `getType` of a node, or a step that gives up and leaves the file to ESLint.
pub trait Typer<'v> {
    fn type_of(&self, node: Node<'v>) -> Option<Ty<'v>>;
}

pub type Thunk<'v> = Rc<dyn Fn(&dyn Typer<'v>) -> Option<Ty<'v>> + 'v>;
pub type Items<'v> = Rc<dyn Fn(&dyn Typer<'v>) -> Vec<Option<Ty<'v>>> + 'v>;
pub type Props<'v> = Rc<dyn Fn(&dyn Typer<'v>) -> Vec<(String, Thunk<'v>)> + 'v>;

pub fn fixed(ty: Option<Ty<'_>>) -> Thunk<'_> {
    Rc::new(move |_| ty.clone())
}

pub fn of_node(node: Node<'_>) -> Thunk<'_> {
    Rc::new(move |typer| typer.type_of(node))
}

#[derive(Clone)]
pub enum Ty<'v> {
    Str,
    Num,
    Bool,
    BigInt,
    RegExp,
    Global,
    /// A type the plugin names by a bare string: `"undefined"` or `"null"`.
    Name(&'static str),
    Object(Rc<Props<'v>>),
    Function(Rc<Function<'v>>),
    Array(Rc<Array<'v>>),
    Map(Rc<(Thunk<'v>, Thunk<'v>)>),
    Set(Rc<Thunk<'v>>),
    Iterable(Rc<Thunk<'v>>),
    Union(Rc<Vec<Ty<'v>>>),
}

pub enum Return<'v> {
    Builtin(Builtin),
    Lazy(Thunk<'v>),
}

pub struct Function<'v> {
    pub returns: Return<'v>,
    pub statics: Option<Statics>,
}

pub struct Array<'v> {
    pub items: Items<'v>,
    pub tuple: bool,
    /// Which of the plugin's shared arrays this is, `UNKNOWN_ARRAY` or `STRING_ARRAY`, 0 for one of its own.
    tag: u8,
    /// `unknownIndex` of the collection: where the first unknown item was met, once one was.
    unknown: Cell<Option<usize>>,
}

pub fn function(returns: Return<'_>) -> Ty<'_> {
    Ty::Function(Rc::new(Function { returns, statics: None }))
}

pub fn array(items: Items<'_>, tuple: bool) -> Ty<'_> {
    Ty::Array(Rc::new(Array {
        items,
        tuple,
        tag: 0,
        unknown: Cell::new(None),
    }))
}

/// One of the arrays the plugin shares, the same instance wherever it is used.
pub fn tagged(items: Items<'_>, tag: u8) -> Ty<'_> {
    Ty::Array(Rc::new(Array {
        items,
        tuple: false,
        tag,
        unknown: Cell::new(None),
    }))
}

/// `hasType`.
pub fn has(ty: Option<&Ty>, name: &str) -> bool {
    ty.is_some_and(|ty| ty.has(name))
}

/// `TypeUnionOrIntersection.buildType`: the one type when all are equal, else their union.
pub fn build<'v>(typer: &dyn Typer<'v>, items: Vec<Option<Ty<'v>>>) -> Option<Ty<'v>> {
    let all = distinct(items);
    let first = all.first()?;
    if all.iter().all(|other| equals(typer, first, other)) {
        return Some(first.clone());
    }
    Some(Ty::Union(Rc::new(all)))
}

/// `TypeCollection.all`: the known items, each instance once.
fn distinct(items: Vec<Option<Ty<'_>>>) -> Vec<Ty<'_>> {
    let mut all: Vec<Ty> = Vec::new();
    for item in items.into_iter().flatten() {
        if !all.iter().any(|seen| same(seen, &item)) {
            all.push(item);
        }
    }
    all
}

/// `===` of two types.
fn same<'v>(left: &Ty<'v>, right: &Ty<'v>) -> bool {
    match (left, right) {
        (Ty::Name(a), Ty::Name(b)) => a == b,
        (Ty::Object(a), Ty::Object(b)) => Rc::ptr_eq(a, b),
        (Ty::Function(a), Ty::Function(b)) => match (&a.returns, &b.returns) {
            (Return::Builtin(x), Return::Builtin(y)) => x == y && a.statics == b.statics,
            _ => Rc::ptr_eq(a, b),
        },
        (Ty::Array(a), Ty::Array(b)) => Rc::ptr_eq(a, b) || (a.tag != 0 && a.tag == b.tag),
        (Ty::Map(a), Ty::Map(b)) => Rc::ptr_eq(a, b),
        (Ty::Set(a), Ty::Set(b)) => Rc::ptr_eq(a, b),
        (Ty::Iterable(a), Ty::Iterable(b)) => Rc::ptr_eq(a, b),
        (Ty::Union(a), Ty::Union(b)) => Rc::ptr_eq(a, b),
        _ => std::mem::discriminant(left) == std::mem::discriminant(right) && left.simple(),
    }
}

/// `isEquals`.
pub fn equals<'v>(typer: &dyn Typer<'v>, left: &Ty<'v>, right: &Ty<'v>) -> bool {
    if same(left, right) {
        return true;
    }
    match (left, right) {
        (Ty::Name(_) | Ty::Function(_), _) | (_, Ty::Name(_)) => false,
        (Ty::Object(a), Ty::Object(b)) => objects_equal(typer, a, b),
        (Ty::Array(_) | Ty::Set(_) | Ty::Iterable(_), _) => {
            std::mem::discriminant(left) == std::mem::discriminant(right)
                && maybe_equal(typer, left.iterate(typer).as_ref(), right.iterate(typer).as_ref())
        }
        (Ty::Map(_), Ty::Map(_)) => (0..2).all(|index| {
            maybe_equal(
                typer,
                left.param(typer, index).as_ref(),
                right.param(typer, index).as_ref(),
            )
        }),
        (Ty::Union(a), Ty::Union(b)) => a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| equals(typer, x, y)),
        _ => std::mem::discriminant(left) == std::mem::discriminant(right),
    }
}

fn maybe_equal<'v>(typer: &dyn Typer<'v>, left: Option<&Ty<'v>>, right: Option<&Ty<'v>>) -> bool {
    match (left, right) {
        (Some(a), Some(b)) => equals(typer, a, b),
        (None, None) => true,
        _ => false,
    }
}

/// `allProperties`: each name once, the first it yields.
pub fn all_properties<'v>(typer: &dyn Typer<'v>, props: &Props<'v>) -> Vec<(String, Thunk<'v>)> {
    let mut seen: Vec<(String, Thunk)> = Vec::new();
    for (name, value) in props(typer) {
        if !seen.iter().any(|(known, _)| *known == name) {
            seen.push((name, value));
        }
    }
    seen
}

/// `TypeObject.equals`: every property of the left in the right, read in the order the plugin's iterators read them.
fn objects_equal<'v>(typer: &dyn Typer<'v>, left: &Props<'v>, right: &Props<'v>) -> bool {
    let theirs = all_properties(typer, right);
    let mut read = 0;
    for (name, value) in all_properties(typer, left) {
        let found = if let Some((_, other)) = theirs[..read].iter().find(|(known, _)| *known == name) {
            other.clone()
        } else {
            let Some(at) = theirs[read..].iter().position(|(known, _)| *known == name) else {
                return false;
            };
            read += at + 1;
            theirs[read - 1].1.clone()
        };
        if !maybe_equal(typer, value(typer).as_ref(), found(typer).as_ref()) {
            return false;
        }
    }
    read == theirs.len()
}

impl<'v> Ty<'v> {
    fn simple(&self) -> bool {
        matches!(
            self,
            Ty::Str | Ty::Num | Ty::Bool | Ty::BigInt | Ty::RegExp | Ty::Global
        )
    }

    pub fn has(&self, name: &str) -> bool {
        match self {
            Ty::Str => name == "String",
            Ty::Num => name == "Number",
            Ty::Bool => name == "Boolean",
            Ty::BigInt => name == "BigInt",
            Ty::RegExp => name == "RegExp",
            Ty::Name(own) => *own == name,
            Ty::Object(_) => name == "Object",
            Ty::Function(_) => name == "Function",
            Ty::Array(_) => name == "Array",
            Ty::Map(_) => name == "Map",
            Ty::Set(_) => name == "Set",
            Ty::Global | Ty::Iterable(_) => false,
            Ty::Union(all) => all.iter().any(|member| member.has(name)),
        }
    }

    /// The items of an array, as its collection yields them, and the index of the first unknown one noted.
    fn items(array: &Array<'v>, typer: &dyn Typer<'v>) -> Vec<Option<Ty<'v>>> {
        let items = (array.items)(typer);
        if array.unknown.get().is_none() {
            array.unknown.set(items.iter().position(Option::is_none));
        }
        items
    }

    /// `TypeArray.at`, through `TypeCollection.tuple`.
    pub fn at(&self, typer: &dyn Typer<'v>, index: usize) -> Option<Ty<'v>> {
        let Ty::Array(array) = self else { return None };
        if !array.tuple {
            return None;
        }
        let mut yielded = 0;
        for (position, item) in (array.items)(typer).into_iter().enumerate() {
            let Some(item) = item else {
                if array.unknown.get().is_none() {
                    array.unknown.set(Some(position));
                }
                continue;
            };
            if array.unknown.get().is_some_and(|first| yielded < first) {
                return None;
            }
            if yielded == index {
                return Some(item);
            }
            yielded += 1;
        }
        None
    }

    pub fn param(&self, typer: &dyn Typer<'v>, index: usize) -> Option<Ty<'v>> {
        match (self, index) {
            (Ty::Array(array), 0) => build(typer, Self::items(array, typer)),
            (Ty::Map(pair), 0) => (pair.0)(typer),
            (Ty::Map(pair), 1) => (pair.1)(typer),
            (Ty::Set(item) | Ty::Iterable(item), 0) => item(typer),
            _ => None,
        }
    }

    pub fn iterate(&self, typer: &dyn Typer<'v>) -> Option<Ty<'v>> {
        match self {
            Ty::Str => Some(Ty::Str),
            Ty::Array(_) | Ty::Set(_) | Ty::Iterable(_) => self.param(typer, 0),
            Ty::Map(pair) => {
                let pair = pair.clone();
                Some(array(
                    Rc::new(move |typer| vec![(pair.0)(typer), (pair.1)(typer)]),
                    true,
                ))
            }
            Ty::Union(all) => build(typer, all.iter().map(|member| member.iterate(typer)).collect()),
            _ => None,
        }
    }

    pub fn property(&self, typer: &dyn Typer<'v>, name: &str) -> Option<Ty<'v>> {
        super::tables::property(self, typer, name)
    }

    /// `returnType(thisType, argTypes, meta)`.
    pub fn returns(
        &self,
        typer: &dyn Typer<'v>,
        this: Option<Thunk<'v>>,
        arguments: &[Option<Thunk<'v>>],
        construct: bool,
    ) -> Option<Ty<'v>> {
        match self {
            Ty::Function(function) => match &function.returns {
                Return::Lazy(thunk) => thunk(typer),
                Return::Builtin(builtin) => super::calls::call(*builtin, typer, this, arguments, construct),
            },
            Ty::Union(all) => build(
                typer,
                all.iter()
                    .map(|member| member.returns(typer, this.clone(), arguments, false))
                    .collect(),
            ),
            _ => None,
        }
    }
}
