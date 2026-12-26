use super::super::values::{Step, Value};
use super::{Site, Walk};
use crate::java::bytecode::pool::Member;

const NUMBERS: &[&str] = &[
    "java/lang/Integer",
    "java/lang/Long",
    "java/lang/Short",
    "java/lang/Byte",
    "java/lang/Double",
    "java/lang/Float",
    "java/lang/Number",
    "java/lang/Boolean",
    "java/lang/Character",
];
const DECIMALS: &[&str] = &["java/math/BigDecimal", "java/math/BigInteger"];
const OPTIONALS: &[&str] = &["java/util/Optional", "java/util/OptionalInt", "java/util/OptionalLong"];
const SAME_LIST: &[&str] = &[
    "stream",
    "parallelStream",
    "toList",
    "sorted",
    "distinct",
    "limit",
    "skip",
    "iterator",
    "listIterator",
    "boxed",
    "entrySet",
    "values",
    "keySet",
    "getContent",
    "unmodifiableList",
    "sequential",
    "subList",
    "spliterator",
    "toArray",
];
const RENEWED: &[&str] = &[
    "valueOf",
    "toString",
    "parseInt",
    "parseLong",
    "decode",
    "fromString",
    "toBigInteger",
];
const SAME_TEXT: &[&str] = &["trim", "strip", "toUpperCase", "toLowerCase", "intern", "toString"];
const LISTS: &[&str] = &["java/util/", "java/lang/Iterable", "org/springframework/data/domain/"];

fn ends_as_list(name: &str) -> bool {
    ["toList", "toSet", "toUnmodifiableList", "toUnmodifiableSet"].contains(&name)
}

impl Walk<'_> {
    pub fn built(&mut self, member: &Member, arguments: &[Value]) {
        let Some((this, given)) = arguments.split_first() else {
            return;
        };
        let Some(class) = self.class_made(this) else { return };
        self.build(this, &class);
        if member.owner.starts_with("java/util/") {
            for list in given
                .iter()
                .filter(|value| value.row().is_some() || self.contents(value).is_some())
                .cloned()
                .collect::<Vec<_>>()
            {
                self.put_in(this, &list);
            }
        }
    }

    fn comes_from_outside(&self, value: &Value) -> bool {
        match value {
            Value::Parameter(place) => *place > 0,
            Value::Made(_) => self.class_made(value).is_none(),
            Value::Field(inner, _) | Value::Item(inner, _) => self.comes_from_outside(inner),
            _ => false,
        }
    }

    pub fn library_call(&mut self, at: Site, member: &Member, arguments: &[Value], fixed: bool) -> Option<Value> {
        let owner = &*member.owner;
        let name = &*member.name;
        let first = arguments.first().cloned();
        if owner == "java/lang/String" && SAME_TEXT.contains(&name) {
            return first;
        }
        if NUMBERS.contains(&owner) || owner == "java/util/UUID" || owner == "java/lang/String" && fixed {
            return self.number_call(at, member, arguments);
        }
        if DECIMALS.contains(&owner) {
            return self.decimal_call(at, name, arguments, fixed);
        }
        match owner {
            "java/lang/Math" | "java/lang/StrictMath" => return self.math_call(at, name, arguments),
            "java/util/Objects" if name == "requireNonNull" => return first,
            "java/util/Objects" if name.starts_with("requireNonNullElse") => {
                return Some(Value::any(
                    arguments.iter().filter(|value| self.function(value).is_none()).cloned(),
                ));
            }
            "java/util/stream/Collectors" => return Some(self.collector(name)),
            _ => {}
        }
        if OPTIONALS.contains(&owner) {
            return self.optional_call(at, name, arguments, fixed);
        }
        let index = &self.program().index;
        let keeps_its_own = self
            .class_made(first.as_ref()?)
            .is_some_and(|class| index.is_project(&class));
        if LISTS.iter().any(|package| owner.starts_with(package)) && !keeps_its_own {
            return self.list_call(at, member, arguments, fixed);
        }
        None
    }

    fn collector(&mut self, name: &str) -> Value {
        if ends_as_list(name) {
            Value::Text("list".into())
        } else {
            self.make(None)
        }
    }

    fn number_call(&mut self, at: Site, member: &Member, arguments: &[Value]) -> Option<Value> {
        let name = &*member.name;
        if name == "sum" && arguments.len() == 2 {
            return Some(Value::math(
                Step::Add,
                arguments[0].clone(),
                arguments[1].clone(),
                at.frame,
            ));
        }
        if name == "max" || name == "min" {
            return Some(self.one_of(name, arguments));
        }
        (name.ends_with("Value") || RENEWED.contains(&name)).then(|| arguments.first().cloned())?
    }

    fn one_of(&self, name: &str, arguments: &[Value]) -> Value {
        let given = name == "max"
            && arguments
                .iter()
                .flat_map(Value::ways)
                .any(|way| self.comes_from_outside(way));
        if given {
            Value::Unknown
        } else {
            Value::any(arguments.iter().cloned())
        }
    }

    fn step(at: Site, step: Step, arguments: &[Value]) -> Option<Value> {
        let [left, right, ..] = arguments else { return None };
        Some(Value::math(step, left.clone(), right.clone(), at.frame))
    }

    fn math_call(&mut self, at: Site, name: &str, arguments: &[Value]) -> Option<Value> {
        match name {
            "max" | "min" => Some(self.one_of(name, arguments)),
            "abs" | "round" | "floor" | "ceil" | "toIntExact" | "rint" => arguments.first().cloned(),
            "clamp" => Some(Value::any(arguments.iter().cloned())),
            "addExact" => Self::step(at, Step::Add, arguments),
            "subtractExact" => Self::step(at, Step::Subtract, arguments),
            "multiplyExact" | "floorDiv" => Self::step(at, Step::Scale, arguments),
            "incrementExact" => Self::step(at, Step::Add, &[arguments.first()?.clone(), Value::Int(1)]),
            "decrementExact" => Self::step(at, Step::Subtract, &[arguments.first()?.clone(), Value::Int(1)]),
            _ => None,
        }
    }

    fn decimal_call(&mut self, at: Site, name: &str, arguments: &[Value], fixed: bool) -> Option<Value> {
        match name {
            "valueOf" if fixed => arguments.first().cloned(),
            "add" => Self::step(at, Step::Add, arguments),
            "subtract" => Self::step(at, Step::Subtract, arguments),
            "multiply" | "divide" => Self::step(at, Step::Scale, arguments),
            "negate" => Self::step(at, Step::Scale, &[arguments.first()?.clone(), Value::Int(-1)]),
            "max" | "min" => Some(self.one_of(name, arguments)),
            "setScale" | "round" | "stripTrailingZeros" | "abs" | "plus" => arguments.first().cloned(),
            _ if name.ends_with("Value") || name.ends_with("ValueExact") => arguments.first().cloned(),
            _ => None,
        }
    }

    fn optional_call(&mut self, at: Site, name: &str, arguments: &[Value], fixed: bool) -> Option<Value> {
        let this = arguments.first()?.clone();
        let function = arguments.get(1);
        Some(match name {
            "empty" => Value::Nothing,
            "of" | "ofNullable" if fixed => this,
            "get" | "orElseThrow" | "stream" | "getAsInt" | "getAsLong" => this,
            "orElse" => Value::any([this, function?.clone()]),
            "orElseGet" | "or" => {
                let other = self.apply(at, function?, &[]);
                Value::any([this, other])
            }
            "ifPresent" => self.apply(at, function?, &[this]),
            "ifPresentOrElse" => {
                self.apply(at, function?, &[this]);
                self.apply(at, arguments.get(2)?, &[])
            }
            "map" | "flatMap" => self.apply(at, function?, &[this]),
            "filter" => {
                self.apply(at, function?, std::slice::from_ref(&this));
                this
            }
            _ => return None,
        })
    }

    fn list_call(&mut self, at: Site, member: &Member, arguments: &[Value], fixed: bool) -> Option<Value> {
        let name = &*member.name;
        if fixed {
            return self.list_maker(name, arguments);
        }
        let this = arguments.first()?.clone();
        let place = Value::Place(at.frame, at.index);
        let given = arguments.get(1);
        Some(match name {
            _ if SAME_LIST.contains(&name) => this,
            "next" | "previous" | "nextElement" => self.element(&this, &place),
            "getKey" => this.field("key"),
            "getValue" => this.field("value"),
            "get" | "getOrDefault" | "getFirst" | "getLast" | "findFirst" | "findAny" | "remove" | "poll"
            | "orElseThrow" => self.element(&this, &given.cloned().unwrap_or(place)),
            "forEach" | "forEachOrdered" | "peek" | "filter" | "anyMatch" | "allMatch" | "noneMatch" | "removeIf" => {
                let pairs = member.desc.contains("java/util/function/BiConsumer");
                let element = self.element(&this, &place);
                let pair = [element.field("key"), element.field("value")];
                let taken = if pairs {
                    &pair[..]
                } else {
                    std::slice::from_ref(&element)
                };
                self.apply(at, given?, taken);
                this
            }
            "map" | "mapToObj" => {
                let element = self.element(&this, &place);
                let value = self.apply(at, given?, &[element]);
                self.list_of(value)
            }
            "add" | "addAll" | "offer" | "push" | "addLast" | "addFirst" => {
                self.put_in(&this, arguments.last()?);
                Value::Unknown
            }
            "collect" if given == Some(&Value::Text("list".into())) => this,
            _ => return None,
        })
    }

    fn list_maker(&mut self, name: &str, arguments: &[Value]) -> Option<Value> {
        if ![
            "of",
            "asList",
            "singletonList",
            "singleton",
            "ofNullable",
            "unmodifiableList",
            "copyOf",
        ]
        .contains(&name)
        {
            return None;
        }
        if let [only] = arguments
            && self.contents(only).is_some()
        {
            return Some(only.clone());
        }
        let list = self.make(None);
        for value in arguments {
            self.put_in(&list, value);
        }
        Some(list)
    }
}
