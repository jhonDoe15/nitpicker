//! The type of what a call gives, as far as it is written down.
use super::super::calls::Called;
use super::super::{Meaning, Typed, World};
use crate::typescript::unchanged_search::code::types::Type;
use crate::typescript::unchanged_search::code::{Id, Kind};

const PLAIN: &str = " has includes indexOf lastIndexOf findIndex findLastIndex some every join trim trimStart trimEnd \
toFixed toPrecision toString toLowerCase toUpperCase toLocaleLowerCase toLocaleUpperCase toLocaleString \
toLocaleDateString toLocaleTimeString toISOString padStart padEnd repeat replace replaceAll startsWith endsWith substr \
substring charAt charCodeAt codePointAt localeCompare search test normalize getTime valueOf getFullYear getMonth \
getDate getDay getHours getMinutes getSeconds getMilliseconds getTimezoneOffset push unshift delete hasOwnProperty \
isSubsetOf isSupersetOf isDisjointFrom ";
const SAME: [&str; 11] = [
    "filter",
    "slice",
    "sort",
    "toSorted",
    "reverse",
    "toReversed",
    "concat",
    "splice",
    "with",
    "fill",
    "add",
];
const ELEMENT: [&str; 6] = ["find", "findLast", "pop", "shift", "at", "get"];

impl World {
    fn callback_type(&self, module: usize, callback: Option<Id>) -> Typed {
        match callback.map(|callback| self.meaning(module, callback)) {
            Some(Meaning::Function(home, function)) => self.answer_type(home, function),
            _ => self.unknown(),
        }
    }

    pub(super) fn call_type(&self, module: usize, id: Id) -> Typed {
        let code = self.module(module);
        let Kind::Call { callee, given, .. } = code.kind(id) else {
            return self.unknown();
        };
        let first = given.first().map(|item| item.value);
        let list_of = |element: Typed| Typed {
            module: element.module,
            written: Type::List(Box::new(element.written)),
        };
        let plain = || Typed {
            module,
            written: Type::Plain,
        };
        match self.called(module, id) {
            Called::Project {
                module: home, function, ..
            } => self.answer_type(home, function),
            Called::Class { module: home, class } => Typed {
                module: home,
                written: Type::Instance(class),
            },
            Called::Method { object, name } => {
                let owner = self.type_of(module, object);
                match name.as_str() {
                    name if PLAIN.contains(&format!(" {name} ")) => plain(),
                    name if SAME.contains(&name) => owner,
                    name if ELEMENT.contains(&name) => match (&owner.written, name) {
                        (Type::Named(kind, given), "get") if kind.ends_with("Map") => {
                            self.settled(owner.module, &given.get(1).cloned().unwrap_or(Type::Unknown))
                        }
                        _ => self.element(&owner),
                    },
                    "map" => list_of(self.callback_type(module, first)),
                    "flatMap" => {
                        let inner = self.callback_type(module, first);
                        if matches!(inner.written, Type::List(_)) {
                            inner
                        } else {
                            list_of(self.unknown())
                        }
                    }
                    "split" | "match" => Typed {
                        module,
                        written: Type::List(Box::new(Type::Plain)),
                    },
                    "keys" | "values" => {
                        let part = usize::from(name == "values");
                        match &owner.written {
                            Type::Named(_, given) => {
                                list_of(self.settled(owner.module, &given.get(part).cloned().unwrap_or(Type::Unknown)))
                            }
                            _ if part == 0 => Typed {
                                module,
                                written: Type::List(Box::new(Type::Plain)),
                            },
                            _ => owner,
                        }
                    }
                    "reduce" | "reduceRight" => match given.get(1) {
                        Some(start) if self.is_plain(module, start.value) => plain(),
                        Some(start) => self.type_of(module, start.value),
                        None => self.element(&owner),
                    },
                    _ => self.unknown(),
                }
            }
            Called::Global { name, .. } => match name.as_str() {
                "Object.keys" => Typed {
                    module,
                    written: Type::List(Box::new(Type::Plain)),
                },
                "Object.values" | "Object.entries" => {
                    let Some(object) = first.map(|first| self.type_of(module, first)) else {
                        return self.unknown();
                    };
                    let value = match object.written {
                        Type::Record(_, value) | Type::Shape { index: Some(value), .. } => *value,
                        _ => Type::Unknown,
                    };
                    let element = if name == "Object.values" {
                        value
                    } else {
                        Type::Tuple(vec![Type::Plain, value])
                    };
                    Typed {
                        module: object.module,
                        written: Type::List(Box::new(element)),
                    }
                }
                "Array.from" => match given.get(1) {
                    Some(callback) => list_of(self.callback_type(module, Some(callback.value))),
                    None => first.map_or_else(
                        || self.unknown(),
                        |first| list_of(self.element(&self.type_of(module, first))),
                    ),
                },
                "Object.assign" | "Object.freeze" => {
                    first.map_or_else(|| self.unknown(), |first| self.type_of(module, first))
                }
                "Set" => match first.map(|first| self.element(&self.type_of(module, first))) {
                    Some(element) => list_of(element),
                    None => list_of(self.unknown()),
                },
                "Map" | "WeakMap" | "WeakSet" | "Date" | "RegExp" => {
                    if matches!(code.kind(*callee), Kind::Global(_)) {
                        Typed {
                            module,
                            written: Type::Named(name, Vec::new()),
                        }
                    } else {
                        self.unknown()
                    }
                }
                name if name.starts_with("Math.")
                    || ["String", "Number", "Boolean", "parseInt", "parseFloat"].contains(&name) =>
                {
                    plain()
                }
                "path.parse" => self.unknown(),
                name if name.starts_with("path.") => plain(),
                "JSON.stringify" | "Date.now" | "Number.parseInt" | "Number.parseFloat" | "Array.isArray" => plain(),
                _ => self.unknown(),
            },
            Called::Parameter(function, index) => match &code.function(function).parameters[index].written {
                Some(Type::Function(back)) => self.settled(module, back),
                _ => self.unknown(),
            },
            Called::Unread => self.unread_type(module, id),
        }
    }

    fn unread_type(&self, module: usize, id: Id) -> Typed {
        let code = self.module(module);
        let Kind::Call { callee, given, .. } = code.kind(id) else {
            return self.unknown();
        };
        let named = match code.kind(*callee) {
            Kind::Name(symbol) => code.symbols[*symbol].name.as_str(),
            Kind::Member { name, .. } => name.as_str(),
            _ => "",
        };
        if named == "useMemo" {
            return self.callback_type(module, given.first().map(|first| first.value));
        }
        let function = self.type_of(module, *callee);
        match &function.written {
            Type::Function(back) => self.settled(function.module, back),
            _ => self.unknown(),
        }
    }
}
