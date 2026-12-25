//! What the built-in functions the type tracker knows return when called.
use super::data::{Thunk, Ty, Typer, all_properties, array, fixed, tagged};
use super::tables::{Builtin, Statics, builtin};
use std::rc::Rc;

fn self_of<'v>(typer: &dyn Typer<'v>, this: &Option<Thunk<'v>>) -> Option<Ty<'v>> {
    this.as_ref().and_then(|this| this(typer))
}

fn iterable<'v>(item: Thunk<'v>) -> Option<Ty<'v>> {
    Some(Ty::Iterable(Rc::new(item)))
}

fn lazy_param<'v>(this: &Option<Thunk<'v>>, index: usize) -> Thunk<'v> {
    let this = this.clone();
    Rc::new(move |typer| self_of(typer, &this).and_then(|own| own.param(typer, index)))
}

fn lazy_iterate<'v>(this: &Option<Thunk<'v>>) -> Thunk<'v> {
    let this = this.clone();
    Rc::new(move |typer| self_of(typer, &this).and_then(|own| own.iterate(typer)))
}

/// `returnType` of a built-in function.
pub fn call<'v>(
    kind: Builtin,
    typer: &dyn Typer<'v>,
    this: Option<Thunk<'v>>,
    arguments: &[Option<Thunk<'v>>],
    construct: bool,
) -> Option<Ty<'v>> {
    let argument = |index: usize| arguments.get(index).cloned().flatten();
    match kind {
        Builtin::Unknown => None,
        Builtin::Void => Some(Ty::Name("undefined")),
        Builtin::Str => Some(Ty::Str),
        Builtin::Num => Some(Ty::Num),
        Builtin::Bool => Some(Ty::Bool),
        Builtin::UnknownArray => Some(unknown_array()),
        Builtin::StringArray => Some(tagged(Rc::new(|_| vec![Some(Ty::Str)]), STRING_ARRAY)),
        Builtin::UnknownObject => Some(Ty::Object(Rc::new(Rc::new(|_| Vec::new())))),
        Builtin::RegExp => Some(Ty::RegExp),
        Builtin::BigInt => Some(Ty::BigInt),
        Builtin::Bound | Builtin::ArraySelf | Builtin::MapSelf | Builtin::SetSelf => self_of(typer, &this),
        Builtin::ArrayElement => self_of(typer, &this).and_then(|own| own.param(typer, 0)),
        Builtin::MapValue => self_of(typer, &this).and_then(|own| own.param(typer, 1)),
        Builtin::Concat => {
            let mut parts = vec![this];
            parts.extend(arguments.iter().cloned());
            Some(array(
                Rc::new(move |typer| {
                    parts
                        .iter()
                        .map(|part| self_of(typer, part).and_then(|own| own.iterate(typer)))
                        .collect()
                }),
                false,
            ))
        }
        Builtin::ArrayEntries => iterable(Rc::new(move |_| {
            let this = this.clone();
            Some(array(Rc::new(move |typer| entry_items(typer, &this)), false))
        })),
        Builtin::ArrayKeys => iterable(fixed(Some(Ty::Num))),
        Builtin::ArrayValues | Builtin::SetKeys | Builtin::SetValues => iterable(lazy_iterate(&this)),
        Builtin::MapKeys => iterable(lazy_param(&this, 0)),
        Builtin::MapValues => iterable(lazy_param(&this, 1)),
        Builtin::MapEntries => pair_entries(lazy_param(&this, 0), lazy_param(&this, 1)),
        Builtin::SetEntries => pair_entries(lazy_iterate(&this), lazy_iterate(&this)),
        Builtin::ArrayMap => {
            let (callback, this) = (argument(0), this);
            Some(array(Rc::new(move |typer| map_items(typer, &callback, &this)), false))
        }
        Builtin::ReturnArgument => argument(0).and_then(|first| first(typer)),
        Builtin::Assign => {
            let mut parts = vec![this];
            parts.extend(arguments.iter().cloned());
            Some(Ty::Object(Rc::new(Rc::new(move |typer| assigned(typer, &parts)))))
        }
        Builtin::Constructor(statics) => construct_call(statics, typer, arguments, construct),
    }
}

const UNKNOWN_ARRAY: u8 = 1;
const STRING_ARRAY: u8 = 2;

pub fn unknown_array<'v>() -> Ty<'v> {
    tagged(Rc::new(|_| Vec::new()), UNKNOWN_ARRAY)
}

fn entry_items<'v>(typer: &dyn Typer<'v>, this: &Option<Thunk<'v>>) -> Vec<Option<Ty<'v>>> {
    match self_of(typer, this) {
        Some(own) => vec![Some(Ty::Num), own.iterate(typer)],
        None => vec![Some(Ty::Num)],
    }
}

fn pair_entries<'v>(first: Thunk<'v>, second: Thunk<'v>) -> Option<Ty<'v>> {
    iterable(Rc::new(move |_| {
        let (first, second) = (first.clone(), second.clone());
        Some(array(Rc::new(move |typer| vec![first(typer), second(typer)]), true))
    }))
}

fn map_items<'v>(typer: &dyn Typer<'v>, callback: &Option<Thunk<'v>>, this: &Option<Thunk<'v>>) -> Vec<Option<Ty<'v>>> {
    let Some(function) = callback.as_ref().and_then(|callback| callback(typer)) else {
        return Vec::new();
    };
    let item = lazy_iterate(this);
    vec![function.returns(typer, this.clone(), &[Some(item), Some(fixed(Some(Ty::Num)))], false)]
}

fn assigned<'v>(typer: &dyn Typer<'v>, parts: &[Option<Thunk<'v>>]) -> Vec<(String, super::data::Thunk<'v>)> {
    let mut found = Vec::new();
    for part in parts.iter().rev() {
        if let Some(Ty::Object(props)) = self_of(typer, part) {
            found.extend(all_properties(typer, &props));
        }
    }
    found
}

fn construct_call<'v>(
    statics: Statics,
    typer: &dyn Typer<'v>,
    arguments: &[Option<Thunk<'v>>],
    construct: bool,
) -> Option<Ty<'v>> {
    let first = || arguments.first().cloned().flatten().and_then(|first| first(typer));
    match statics {
        Statics::String => Some(Ty::Str),
        Statics::Number => Some(Ty::Num),
        Statics::Boolean => Some(Ty::Bool),
        Statics::RegExp => Some(Ty::RegExp),
        Statics::BigInt => Some(Ty::BigInt),
        Statics::Array => Some(unknown_array()),
        Statics::Object => first().or_else(|| call(Builtin::UnknownObject, typer, None, &[], false)),
        Statics::Function => builtin(Builtin::Unknown),
        Statics::Map if construct => Some(map_of(typer, first())),
        Statics::Set if construct => Some(match first() {
            Some(argument) => Ty::Set(Rc::new(Rc::new(move |typer| argument.iterate(typer)))),
            None => Ty::Set(Rc::new(fixed(None))),
        }),
        Statics::Map | Statics::Set => None,
    }
}

fn map_of<'v>(typer: &dyn Typer<'v>, argument: Option<Ty<'v>>) -> Ty<'v> {
    if let Some(argument @ Ty::Array(_)) = argument
        && let Some(entry @ Ty::Array(_)) = argument.iterate(typer)
    {
        let other = entry.clone();
        return Ty::Map(Rc::new((
            Rc::new(move |typer| entry.at(typer, 0)),
            Rc::new(move |typer| other.at(typer, 1)),
        )));
    }
    Ty::Map(Rc::new((fixed(None), fixed(None))))
}
