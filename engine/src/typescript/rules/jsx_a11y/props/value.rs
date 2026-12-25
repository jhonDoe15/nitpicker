//! The JavaScript values jsx-ast-utils-x computes for a prop, and the coercions the plugin's rules then apply to
//! them. A value the engine cannot follow exactly (a bigint, a regular expression, an operator on objects whose
//! answer depends on their prototypes, a thrown error) is `Unsure`, and the rule hands the file back to ESLint.
use crate::typescript::rules::support::static_value::coerce;
use crate::typescript::rules::writes::syntax::js_number;

/// The text of the function jsx-ast-utils-x returns for a function expression, which `String` gives.
const CLOSURE_TEXT: &str = "function () {\n    return value;\n  }";

#[derive(Clone, Debug, PartialEq)]
pub enum V {
    Undefined,
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Array(Vec<V>),
    /// A plain object; the rules only ever ask whether it is there, so its properties are not kept.
    Object,
    /// `Array`, `Date`, `Number`, `Object` or `String`, the global functions an identifier of that name gives.
    Builtin(&'static str),
    Math,
    /// The function jsx-ast-utils-x returns for a function or arrow function expression.
    Closure,
    /// A regular expression literal's object, by the text `String` gives it.
    RegExp(String),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Unsure;

pub type Got = Result<V, Unsure>;

impl V {
    pub fn text(text: impl Into<String>) -> V {
        V::Str(text.into())
    }

    pub fn is_nullish(&self) -> bool {
        matches!(self, V::Undefined | V::Null)
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            V::Str(text) => Some(text),
            _ => None,
        }
    }

    fn is_object(&self) -> bool {
        matches!(
            self,
            V::Array(_) | V::Object | V::Builtin(_) | V::Math | V::Closure | V::RegExp(_)
        )
    }

    fn is_function(&self) -> bool {
        matches!(self, V::Builtin(_) | V::Closure)
    }

    /// `ToPrimitive` with no hint.
    pub fn primitive(&self) -> V {
        match self {
            V::Array(_) | V::Object | V::Builtin(_) | V::Math | V::Closure | V::RegExp(_) => V::Str(self.string()),
            other => other.clone(),
        }
    }

    /// `String(value)`.
    pub fn string(&self) -> String {
        match self {
            V::Undefined => "undefined".into(),
            V::Null => "null".into(),
            V::Bool(flag) => flag.to_string(),
            V::Num(number) => js_number(*number),
            V::Str(text) => text.clone(),
            V::Array(items) => joined(items, ","),
            V::Object => "[object Object]".into(),
            V::Builtin(name) => format!("function {name}() {{ [native code] }}"),
            V::Math => "[object Math]".into(),
            V::Closure => CLOSURE_TEXT.into(),
            V::RegExp(text) => text.clone(),
        }
    }

    /// `Number(value)`.
    pub fn number(&self) -> f64 {
        match self.primitive() {
            V::Undefined => f64::NAN,
            V::Null => 0.0,
            V::Bool(flag) => f64::from(u8::from(flag)),
            V::Num(number) => number,
            V::Str(text) => coerce::string_number(&text),
            _ => f64::NAN,
        }
    }

    pub fn truthy(&self) -> bool {
        match self {
            V::Undefined | V::Null => false,
            V::Bool(flag) => *flag,
            V::Num(number) => *number != 0.0 && !number.is_nan(),
            V::Str(text) => !text.is_empty(),
            _ => true,
        }
    }
}

/// `Array.prototype.join`: `undefined` and `null` items as empty text.
pub fn joined(items: &[V], separator: &str) -> String {
    items
        .iter()
        .map(|item| {
            if item.is_nullish() {
                String::new()
            } else {
                item.string()
            }
        })
        .collect::<Vec<_>>()
        .join(separator)
}

/// `===`. Each object the evaluator makes is a new one, so two are the same only as the same global.
pub fn strictly_equal(left: &V, right: &V) -> bool {
    match (left, right) {
        (V::Builtin(one), V::Builtin(other)) => one == other,
        (V::Math, V::Math) => true,
        (V::Num(one), V::Num(other)) => one == other,
        _ if left.is_object() || right.is_object() => false,
        _ => left == right,
    }
}

/// `==`.
pub fn loosely_equal(left: &V, right: &V) -> bool {
    if left.is_nullish() || right.is_nullish() {
        return left.is_nullish() && right.is_nullish();
    }
    if left.is_object() && right.is_object() {
        return strictly_equal(left, right);
    }
    let (left, right) = (left.primitive(), right.primitive());
    match (&left, &right) {
        (V::Str(one), V::Str(other)) => one == other,
        _ => left.number() == right.number(),
    }
}

/// `left < right`, `None` when it is `undefined` (a NaN on either side).
pub fn less_than(left: &V, right: &V) -> Option<bool> {
    let (left, right) = (left.primitive(), right.primitive());
    if let (V::Str(one), V::Str(other)) = (&left, &right) {
        return Some(one.encode_utf16().lt(other.encode_utf16()));
    }
    let (one, other) = (left.number(), right.number());
    (!one.is_nan() && !other.is_nan()).then_some(one < other)
}

fn int32(value: &V) -> i32 {
    coerce::int32(value.number())
}

fn uint32(value: &V) -> u32 {
    int32(value) as u32
}

/// A binary operator of `BinaryExpression.js`; `Ok(V::Undefined)` for an operator it does not know.
pub fn binary(operator: &str, left: &V, right: &V) -> Got {
    let compare = |swap: bool, or_equal: bool| {
        let (one, other) = if swap { (right, left) } else { (left, right) };
        V::Bool(match less_than(one, other) {
            Some(answer) => answer != or_equal,
            None => false,
        })
    };
    Ok(match operator {
        "==" => V::Bool(loosely_equal(left, right)),
        "!=" => V::Bool(!loosely_equal(left, right)),
        "===" => V::Bool(strictly_equal(left, right)),
        "!==" => V::Bool(!strictly_equal(left, right)),
        "<" => compare(false, false),
        ">" => compare(true, false),
        "<=" => compare(true, true),
        ">=" => compare(false, true),
        "<<" => V::Num(f64::from(int32(left).wrapping_shl(uint32(right) & 31))),
        ">>" => V::Num(f64::from(int32(left).wrapping_shr(uint32(right) & 31))),
        ">>>" => V::Num(f64::from(uint32(left).wrapping_shr(uint32(right) & 31))),
        "+" => match (left.primitive(), right.primitive()) {
            (one @ V::Str(_), other) | (one, other @ V::Str(_)) => V::Str(one.string() + &other.string()),
            (one, other) => V::Num(one.number() + other.number()),
        },
        "-" => V::Num(left.number() - right.number()),
        "*" => V::Num(left.number() * right.number()),
        "/" => V::Num(left.number() / right.number()),
        "%" => V::Num(left.number() % right.number()),
        "|" => V::Num(f64::from(int32(left) | int32(right))),
        "^" => V::Num(f64::from(int32(left) ^ int32(right))),
        "&" => V::Num(f64::from(int32(left) & int32(right))),
        "in" if right.is_object() => return Err(Unsure),
        "in" => V::Bool(false),
        "instanceof" if !right.is_function() || !left.is_object() => V::Bool(false),
        "instanceof" => return Err(Unsure),
        _ => V::Undefined,
    })
}
