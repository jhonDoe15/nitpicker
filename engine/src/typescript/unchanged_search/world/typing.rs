//! The type of an expression, as far as it is written down.
use super::calls::{Called, runs_for_each};
use super::{Meaning, Target, Typed, World};
use crate::typescript::unchanged_search::code::types::Type;
use crate::typescript::unchanged_search::code::{From, FunctionId, Id, Key, Kind, Literal, Part, Role, Symbol};

const PLAIN: &str = " has includes indexOf lastIndexOf findIndex findLastIndex some every join trim trimStart trimEnd \
toFixed toPrecision toString toLowerCase toUpperCase toLocaleLowerCase toLocaleUpperCase toLocaleString \
toLocaleDateString toLocaleTimeString toISOString padStart padEnd repeat replace replaceAll startsWith endsWith substr \
substring charAt charCodeAt codePointAt localeCompare search test normalize getTime valueOf getFullYear getMonth \
getDate getDay getHours getMinutes getSeconds getMilliseconds getTimezoneOffset push unshift delete hasOwnProperty \
isSubsetOf isSupersetOf isDisjointFrom ";
const SAME: [&str; 11] =
    ["filter", "slice", "sort", "toSorted", "reverse", "toReversed", "concat", "splice", "with", "fill", "add"];
const ELEMENT: [&str; 6] = ["find", "findLast", "pop", "shift", "at", "get"];

impl World {
    pub fn type_of(&self, module: usize, id: Id) -> Typed {
        if let Some(known) = self.types.borrow().get(&(module, id)) {
            return known.clone();
        }
        self.types.borrow_mut().insert((module, id), self.unknown());
        let found = if self.step() { self.typed(module, id) } else { self.unknown() };
        self.types.borrow_mut().insert((module, id), found.clone());
        found
    }

    pub fn is_plain(&self, module: usize, id: Id) -> bool {
        self.type_of(module, id).is_plain()
    }

    fn typed(&self, module: usize, id: Id) -> Typed {
        let code = self.module(module);
        let own = |written: Type| Typed { module, written };
        match code.kind(id) {
            Kind::Literal(Literal::Other) => self.unknown(),
            Kind::Literal(_) => own(Type::Literal),
            Kind::Template(_) | Kind::Binary { .. } | Kind::Not(_) | Kind::Unary(_) | Kind::Step(_) => own(Type::Plain),
            Kind::Name(symbol) => self.symbol_type(module, *symbol),
            Kind::This => {
                let class = self.class_at(module, id);
                class.map_or_else(|| self.unknown(), |class| own(Type::Instance(class)))
            }
            Kind::Member { object, name } => {
                if let Meaning::Value(home, value) = self.meaning(module, id)
                    && (home, value) != (module, id)
                {
                    return self.type_of(home, value);
                }
                self.member_type(&self.type_of(module, *object), name)
            }
            Kind::Index { object, .. } => {
                let object = self.type_of(module, *object);
                match &object.written {
                    Type::Record(_, value) | Type::Shape { index: Some(value), .. } => self.settled(object.module, value),
                    _ => self.element(&object),
                }
            }
            Kind::Call { .. } => self.call_type(module, id),
            Kind::Array(items) => {
                let first = items.first().map(|item| {
                    let first = self.type_of(module, item.value);
                    if item.spread { self.element(&first) } else { first }
                });
                match first {
                    Some(first) => Typed { module: first.module, written: Type::List(Box::new(widened(first.written))) },
                    None => own(Type::List(Box::new(Type::Unknown))),
                }
            }
            Kind::Object(entries) => {
                let members = entries.iter().filter_map(|(key, value)| match key {
                    Key::Name(name) if self.is_plain(module, *value) => Some((name.clone(), Type::Plain)),
                    _ => None,
                });
                own(Type::Shape { members: members.collect(), index: None })
            }
            Kind::Choice { yes, no, .. } => self.either(module, *yes, *no),
            Kind::Logic { left, right, .. } => self.either(module, *right, *left),
            Kind::Assign { value, .. } => self.type_of(module, *value),
            Kind::Sequence(all) => all.last().map_or_else(|| self.unknown(), |last| self.type_of(module, *last)),
            Kind::Await(value) => {
                let waited = self.type_of(module, *value);
                match &waited.written {
                    Type::Named(name, given) if name == "Promise" => {
                        let given = given.first().cloned().unwrap_or(Type::Unknown);
                        self.settled(waited.module, &given)
                    }
                    _ => self.unknown(),
                }
            }
            _ => self.unknown(),
        }
    }

    fn either(&self, module: usize, first: Id, second: Id) -> Typed {
        let (first, second) = (self.type_of(module, first), self.type_of(module, second));
        match (&first.written, &second.written) {
            (Type::Plain | Type::Literal, Type::Plain | Type::Literal) => Typed { module, written: Type::Plain },
            (Type::Literal, _) => second,
            (Type::List(element), _) if **element == Type::Unknown => second,
            (Type::Plain, _) => self.unknown(),
            _ => first,
        }
    }

    pub fn symbol_type(&self, module: usize, symbol: Symbol) -> Typed {
        let code = self.module(module);
        let named = &code.symbols[symbol];
        if let Some(written) = &named.written {
            return self.settled(module, written);
        }
        match &named.role {
            Role::Enum => return Typed { module, written: Type::Enum },
            Role::Import(source, name) => {
                return match self.import(module, source, name.as_deref()) {
                    Some(Target::Symbol(home, symbol)) if (home, symbol) != (module, symbol) => {
                        self.symbol_type(home, symbol)
                    }
                    Some(Target::Value(home, id)) => self.type_of(home, id),
                    _ => self.unknown(),
                };
            }
            Role::Variable => {}
            _ => return self.unknown(),
        }
        let Some(source) = named.sources.first() else { return self.unknown() };
        let whole = match source.from {
            From::Value(id) => self.type_of(module, id),
            From::Element(list) => self.element(&self.type_of(module, list)),
            From::Key(_) => return Typed { module, written: Type::Plain },
            From::Parameter(function, index) => self.parameter_type(module, function, index),
            From::Unknown => return self.unknown(),
        };
        let whole = source.path.iter().fold(whole, |whole, part| match part {
            Part::Named(name) => self.member_type(&whole, name),
            Part::Item(index) => match &whole.written {
                Type::Tuple(parts) => {
                    self.settled(whole.module, &parts.get(*index).cloned().unwrap_or(Type::Unknown))
                }
                _ => self.element(&whole),
            },
            Part::Rest => self.unknown(),
        });
        let literal = whole.written == Type::Literal;
        Typed { written: if literal { Type::Plain } else { whole.written }, module: whole.module }
    }

    /// The call that a function is written into as an argument, with the place it has there.
    pub fn handed_to(&self, module: usize, function: FunctionId) -> Option<(Id, usize)> {
        let code = self.module(module);
        let node = code.function(function).node;
        let above = code.parent(node);
        let Kind::Call { given, .. } = code.kind(above) else { return None };
        given.iter().position(|item| item.value == node).map(|place| (above, place))
    }

    fn parameter_type(&self, module: usize, function: FunctionId, index: usize) -> Typed {
        let code = self.module(module);
        let parameter = &code.function(function).parameters[index];
        if let Some(written) = &parameter.written {
            return self.settled(module, written);
        }
        match self.handed_to(module, function).map(|(call, place)| (self.called(module, call), call, place)) {
            Some((Called::Method { object, name }, _, 0)) if runs_for_each(&name) => {
                let list = self.type_of(module, object);
                let element = match (name.as_str(), index) {
                    ("reduce" | "reduceRight", 1) | ("sort" | "toSorted", 0 | 1) => true,
                    ("reduce" | "reduceRight", _) => return self.unknown(),
                    (_, 0) => true,
                    (_, 1) => return Typed { module, written: Type::Plain },
                    _ => return list,
                };
                if element && name == "forEach" && matches!(&list.written, Type::Named(kind, _) if kind.ends_with("Map")) {
                    return self.unknown();
                }
                self.element(&list)
            }
            Some((Called::Global { name, .. }, call, 1)) if name == "Array.from" && index == 0 => {
                match code.kind(call) {
                    Kind::Call { given, .. } => self.element(&self.type_of(module, given[0].value)),
                    _ => self.unknown(),
                }
            }
            _ => self.unknown(),
        }
    }

    fn answer_type(&self, module: usize, function: FunctionId) -> Typed {
        let code = self.module(module);
        let function_code = code.function(function);
        if function_code.waits || function_code.yields {
            return self.unknown();
        }
        if let Some(written) = &function_code.returns {
            return self.settled(module, written);
        }
        let answers = code.answers(function);
        let mut kinds = answers.iter().map(|answer| self.type_of(module, *answer));
        let Some(first) = kinds.next() else { return self.unknown() };
        kinds.fold(first, |first, other| match (&first.written, &other.written) {
            (Type::Plain | Type::Literal, Type::Plain | Type::Literal) => first,
            (Type::Literal, _) => other,
            (_, Type::Literal) => first,
            (Type::Plain, _) | (_, Type::Plain) => self.unknown(),
            _ => first,
        })
    }

    fn callback_type(&self, module: usize, callback: Option<Id>) -> Typed {
        match callback.map(|callback| self.meaning(module, callback)) {
            Some(Meaning::Function(home, function)) => self.answer_type(home, function),
            _ => self.unknown(),
        }
    }

    fn call_type(&self, module: usize, id: Id) -> Typed {
        let code = self.module(module);
        let Kind::Call { callee, given, .. } = code.kind(id) else { return self.unknown() };
        let first = given.first().map(|item| item.value);
        let list_of = |element: Typed| Typed { module: element.module, written: Type::List(Box::new(element.written)) };
        let plain = || Typed { module, written: Type::Plain };
        match self.called(module, id) {
            Called::Project { module: home, function, .. } => self.answer_type(home, function),
            Called::Class { module: home, class } => Typed { module: home, written: Type::Instance(class) },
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
                        if matches!(inner.written, Type::List(_)) { inner } else { list_of(self.unknown()) }
                    }
                    "split" | "match" => Typed { module, written: Type::List(Box::new(Type::Plain)) },
                    "keys" | "values" => {
                        let part = usize::from(name == "values");
                        match &owner.written {
                            Type::Named(_, given) => {
                                list_of(self.settled(owner.module, &given.get(part).cloned().unwrap_or(Type::Unknown)))
                            }
                            _ if part == 0 => Typed { module, written: Type::List(Box::new(Type::Plain)) },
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
                "Object.keys" => Typed { module, written: Type::List(Box::new(Type::Plain)) },
                "Object.values" | "Object.entries" => {
                    let Some(object) = first.map(|first| self.type_of(module, first)) else { return self.unknown() };
                    let value = match object.written {
                        Type::Record(_, value) | Type::Shape { index: Some(value), .. } => *value,
                        _ => Type::Unknown,
                    };
                    let element =
                        if name == "Object.values" { value } else { Type::Tuple(vec![Type::Plain, value]) };
                    Typed { module: object.module, written: Type::List(Box::new(element)) }
                }
                "Array.from" => match given.get(1) {
                    Some(callback) => list_of(self.callback_type(module, Some(callback.value))),
                    None => first.map_or_else(|| self.unknown(), |first| list_of(self.element(&self.type_of(module, first)))),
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
                        Typed { module, written: Type::Named(name, Vec::new()) }
                    } else {
                        self.unknown()
                    }
                }
                name if name.starts_with("Math.") || ["String", "Number", "Boolean", "parseInt", "parseFloat"].contains(&name) => {
                    plain()
                }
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
        let Kind::Call { callee, given, .. } = code.kind(id) else { return self.unknown() };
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

fn widened(written: Type) -> Type {
    if written == Type::Literal { Type::Plain } else { written }
}
