//! The prototypes, constructors and global names the plugin's type tracker knows, and what each built-in function
//! returns (`type-data/*.ts` of eslint-plugin-regexp).
use super::data::{Return, Ty, Typer, all_properties, build};
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Builtin {
    Unknown,
    Void,
    Str,
    Num,
    Bool,
    UnknownArray,
    StringArray,
    UnknownObject,
    RegExp,
    BigInt,
    /// `RETURN_SELF` of `function.ts`, the one `bind` returns.
    Bound,
    ArraySelf,
    ArrayElement,
    Concat,
    ArrayEntries,
    ArrayKeys,
    ArrayValues,
    ArrayMap,
    MapSelf,
    MapValue,
    MapEntries,
    MapKeys,
    MapValues,
    SetSelf,
    SetEntries,
    SetKeys,
    SetValues,
    ReturnArgument,
    Assign,
    Constructor(Statics),
}

/// The constructors the global object holds, each with its static properties.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Statics {
    String,
    Number,
    Boolean,
    RegExp,
    BigInt,
    Array,
    Object,
    Function,
    Map,
    Set,
}

pub(super) fn builtin<'v>(kind: Builtin) -> Option<Ty<'v>> {
    let statics = match kind {
        Builtin::Constructor(statics) => Some(statics),
        _ => None,
    };
    Some(Ty::Function(Rc::new(super::data::Function {
        returns: Return::Builtin(kind),
        statics,
    })))
}

const GLOBAL_NAMES: [&str; 27] = [
    "String",
    "Number",
    "Boolean",
    "RegExp",
    "BigInt",
    "Array",
    "Object",
    "Function",
    "Map",
    "Set",
    "isFinite",
    "isNaN",
    "parseFloat",
    "parseInt",
    "decodeURI",
    "decodeURIComponent",
    "encodeURI",
    "encodeURIComponent",
    "escape",
    "unescape",
    "globalThis",
    "window",
    "self",
    "global",
    "undefined",
    "Infinity",
    "NaN",
];

/// Whether the global object of the tracker holds a name.
pub fn is_global_name(name: &str) -> bool {
    GLOBAL_NAMES.contains(&name)
}

fn global<'v>(name: &str) -> Option<Ty<'v>> {
    let constructor = |statics| builtin(Builtin::Constructor(statics));
    match name {
        "String" => constructor(Statics::String),
        "Number" => constructor(Statics::Number),
        "Boolean" => constructor(Statics::Boolean),
        "RegExp" => constructor(Statics::RegExp),
        "BigInt" => constructor(Statics::BigInt),
        "Array" => constructor(Statics::Array),
        "Object" => constructor(Statics::Object),
        "Function" => constructor(Statics::Function),
        "Map" => constructor(Statics::Map),
        "Set" => constructor(Statics::Set),
        "isFinite" | "isNaN" => builtin(Builtin::Bool),
        "parseFloat" | "parseInt" => builtin(Builtin::Num),
        "decodeURI" | "decodeURIComponent" | "encodeURI" | "encodeURIComponent" | "escape" | "unescape" => {
            builtin(Builtin::Str)
        }
        "globalThis" | "window" | "self" | "global" => Some(Ty::Global),
        "undefined" => Some(Ty::Name("undefined")),
        "Infinity" | "NaN" => Some(Ty::Num),
        _ => None,
    }
}

fn object_proto<'v>(name: &str) -> Option<Ty<'v>> {
    match name {
        "constructor" => builtin(Builtin::Unknown),
        "toString" | "toLocaleString" => builtin(Builtin::Str),
        "valueOf" => builtin(Builtin::UnknownObject),
        "hasOwnProperty" | "isPrototypeOf" | "propertyIsEnumerable" => builtin(Builtin::Bool),
        _ => None,
    }
}

const STRING_RETURNS_STRING: [&str; 36] = [
    "toString",
    "charAt",
    "concat",
    "replace",
    "slice",
    "substring",
    "toLowerCase",
    "toLocaleLowerCase",
    "toUpperCase",
    "toLocaleUpperCase",
    "trim",
    "substr",
    "valueOf",
    "normalize",
    "repeat",
    "anchor",
    "big",
    "blink",
    "bold",
    "fixed",
    "fontcolor",
    "fontsize",
    "italics",
    "link",
    "small",
    "strike",
    "sub",
    "sup",
    "padStart",
    "padEnd",
    "trimLeft",
    "trimRight",
    "trimStart",
    "trimEnd",
    "replaceAll",
    "at",
];

fn string_proto<'v>(name: &str) -> Option<Ty<'v>> {
    match name {
        _ if STRING_RETURNS_STRING.contains(&name) || name == "toWellFormed" => builtin(Builtin::Str),
        "charCodeAt" | "indexOf" | "lastIndexOf" | "localeCompare" | "search" | "codePointAt" => builtin(Builtin::Num),
        "match" | "split" => builtin(Builtin::StringArray),
        "includes" | "endsWith" | "startsWith" | "isWellFormed" => builtin(Builtin::Bool),
        "matchAll" => None,
        "length" => Some(Ty::Num),
        "0" => Some(Ty::Str),
        _ => object_proto(name),
    }
}

fn number_proto<'v>(name: &str) -> Option<Ty<'v>> {
    match name {
        "toString" | "toFixed" | "toExponential" | "toPrecision" | "toLocaleString" => builtin(Builtin::Str),
        "valueOf" => builtin(Builtin::Num),
        _ => object_proto(name),
    }
}

fn regexp_proto<'v>(name: &str) -> Option<Ty<'v>> {
    match name {
        "exec" => builtin(Builtin::StringArray),
        "test" => builtin(Builtin::Bool),
        "source" | "flags" => Some(Ty::Str),
        "global" | "ignoreCase" | "multiline" | "sticky" | "unicode" | "dotAll" | "hasIndices" | "unicodeSets" => {
            Some(Ty::Bool)
        }
        "lastIndex" => Some(Ty::Num),
        "compile" => builtin(Builtin::RegExp),
        _ => object_proto(name),
    }
}

fn function_proto<'v>(name: &str) -> Option<Ty<'v>> {
    match name {
        "toString" => builtin(Builtin::Str),
        "bind" => builtin(Builtin::Bound),
        "length" => Some(Ty::Num),
        "name" => Some(Ty::Str),
        "apply" | "call" | "caller" => builtin(Builtin::Unknown),
        "arguments" | "prototype" => None,
        _ => object_proto(name),
    }
}

fn array_proto<'v>(name: &str) -> Option<Ty<'v>> {
    let kind = match name {
        "toString" | "toLocaleString" | "join" => Builtin::Str,
        "pop" | "shift" | "find" | "at" | "findLast" => Builtin::ArrayElement,
        "push" | "unshift" | "indexOf" | "lastIndexOf" | "findIndex" | "findLastIndex" => Builtin::Num,
        "concat" => Builtin::Concat,
        "reverse" | "slice" | "sort" | "splice" | "filter" | "copyWithin" | "toReversed" | "toSorted" | "toSpliced"
        | "with" => Builtin::ArraySelf,
        "every" | "some" | "includes" => Builtin::Bool,
        "forEach" => Builtin::Void,
        "map" => Builtin::ArrayMap,
        "fill" | "flatMap" | "flat" => Builtin::UnknownArray,
        "entries" => Builtin::ArrayEntries,
        "keys" => Builtin::ArrayKeys,
        "values" => Builtin::ArrayValues,
        "length" => return Some(Ty::Num),
        "reduce" | "reduceRight" | "0" => return None,
        _ => return object_proto(name),
    };
    builtin(kind)
}

fn map_proto<'v>(name: &str) -> Option<Ty<'v>> {
    let kind = match name {
        "clear" | "forEach" => Builtin::Void,
        "delete" | "has" => Builtin::Bool,
        "get" => Builtin::MapValue,
        "set" => Builtin::MapSelf,
        "size" => return Some(Ty::Num),
        "entries" => Builtin::MapEntries,
        "keys" => Builtin::MapKeys,
        "values" => Builtin::MapValues,
        _ => return object_proto(name),
    };
    builtin(kind)
}

fn set_proto<'v>(name: &str) -> Option<Ty<'v>> {
    let kind = match name {
        "clear" | "forEach" => Builtin::Void,
        "delete" | "has" | "isDisjointFrom" | "isSubsetOf" | "isSupersetOf" => Builtin::Bool,
        "add" | "difference" | "intersection" | "symmetricDifference" | "union" => Builtin::SetSelf,
        "size" => return Some(Ty::Num),
        "entries" => Builtin::SetEntries,
        "keys" => Builtin::SetKeys,
        "values" => Builtin::SetValues,
        _ => return object_proto(name),
    };
    builtin(kind)
}

fn statics<'v>(statics: Statics, name: &str) -> Option<Ty<'v>> {
    let found = match (statics, name) {
        (Statics::String, "fromCharCode" | "fromCodePoint" | "raw") => builtin(Builtin::Str),
        (
            Statics::Number,
            "MAX_VALUE" | "MIN_VALUE" | "NaN" | "NEGATIVE_INFINITY" | "POSITIVE_INFINITY" | "EPSILON",
        ) => Some(Ty::Num),
        (Statics::Number, "MAX_SAFE_INTEGER" | "MIN_SAFE_INTEGER") => Some(Ty::Num),
        (Statics::Number, "isFinite" | "isInteger" | "isNaN" | "isSafeInteger") => builtin(Builtin::Bool),
        (Statics::Number, "parseFloat" | "parseInt") => builtin(Builtin::Num),
        (
            Statics::RegExp,
            "$1" | "$2" | "$3" | "$4" | "$5" | "$6" | "$7" | "$8" | "$9" | "$_" | "$&" | "$+" | "$`" | "$'",
        ) => Some(Ty::Str),
        (Statics::RegExp, "input" | "lastParen" | "leftContext" | "rightContext") => Some(Ty::Str),
        (Statics::RegExp, "lastMatch") => Some(Ty::Num),
        (Statics::BigInt, "asIntN" | "asUintN") => builtin(Builtin::BigInt),
        (Statics::Array, "isArray") => builtin(Builtin::Bool),
        (Statics::Array, "from" | "of") => builtin(Builtin::UnknownArray),
        (Statics::Object, "getOwnPropertyNames" | "keys") => builtin(Builtin::StringArray),
        (Statics::Object, "seal" | "freeze") => builtin(Builtin::ReturnArgument),
        (Statics::Object, "isSealed" | "isFrozen" | "isExtensible" | "is" | "hasOwn") => builtin(Builtin::Bool),
        (Statics::Object, "assign") => builtin(Builtin::Assign),
        (Statics::Object, "getOwnPropertySymbols" | "values" | "entries") => builtin(Builtin::UnknownArray),
        _ => None,
    };
    found.or_else(|| function_proto(name))
}

/// `propertyType(name)` of each kind of type.
pub fn property<'v>(ty: &Ty<'v>, typer: &dyn Typer<'v>, name: &str) -> Option<Ty<'v>> {
    match ty {
        Ty::Str => string_proto(name),
        Ty::Num => number_proto(name),
        Ty::Bool => {
            if name == "valueOf" {
                builtin(Builtin::Bool)
            } else {
                object_proto(name)
            }
        }
        Ty::BigInt => match name {
            "toString" | "toLocaleString" => builtin(Builtin::Str),
            "valueOf" => builtin(Builtin::BigInt),
            _ => object_proto(name),
        },
        Ty::RegExp => regexp_proto(name),
        Ty::Global => global(name),
        Ty::Name(_) => None,
        Ty::Object(props) => match all_properties(typer, props)
            .into_iter()
            .find(|(known, _)| known == name)
        {
            Some((_, value)) => value(typer),
            None => object_proto(name),
        },
        Ty::Function(function) => match function.statics {
            Some(own) => statics(own, name),
            None => function_proto(name),
        },
        Ty::Array(_) if name == "0" => ty.param(typer, 0),
        Ty::Array(_) => array_proto(name),
        Ty::Map(_) => map_proto(name),
        Ty::Set(_) => set_proto(name),
        Ty::Iterable(_) => object_proto(name),
        Ty::Union(all) => build(typer, all.iter().map(|member| member.property(typer, name)).collect()),
    }
}
