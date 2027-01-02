//! What a value of a method is to `CrossSiteScripting`, and what two paths make of it.

#[derive(Clone)]
pub struct Taint {
    pub direct: bool,
    pub line: usize,
    /// The call the value was read by.
    pub source: usize,
    /// The name of the parameter or header as written.
    pub name: String,
}

#[derive(Clone)]
pub enum Value {
    Clean,
    Empty,
    Tainted(Taint),
    /// A parameter of the method as handed in.
    Parameter(usize),
    /// The writer of a servlet response, or its output stream.
    Writer,
    Stream,
    Builder(Option<Taint>),
}

impl Value {
    pub fn taint(&self) -> Option<&Taint> {
        match self {
            Value::Tainted(taint) => Some(taint),
            _ => None,
        }
    }

    /// What a sink is handed: a builder prints the request value it holds.
    pub fn handed(&self) -> Option<Taint> {
        match self {
            Value::Tainted(taint) => Some(taint.clone()),
            Value::Builder(held) => held.clone().map(|taint| Taint {
                direct: false,
                ..taint
            }),
            _ => None,
        }
    }
}

pub fn derived(taint: &Taint) -> Value {
    Value::Tainted(Taint {
        direct: false,
        ..taint.clone()
    })
}

/// The text `+` makes: the request value of the last part that holds one.
pub fn joined_text(left: &Value, right: &Value) -> Value {
    right.taint().or_else(|| left.taint()).map_or(Value::Clean, derived)
}

/// An empty text changes nothing about a request value; any other makes it derived.
pub fn join(left: &Value, right: &Value) -> Value {
    match (left, right) {
        (Value::Tainted(one), Value::Tainted(two)) => Value::Tainted(Taint {
            direct: one.direct && two.direct,
            ..two.clone()
        }),
        (Value::Tainted(taint), Value::Empty) | (Value::Empty, Value::Tainted(taint)) => {
            Value::Tainted(taint.clone())
        }
        (Value::Tainted(taint), _) | (_, Value::Tainted(taint)) => derived(taint),
        (Value::Writer, Value::Writer) => Value::Writer,
        (Value::Stream, Value::Stream) => Value::Stream,
        (Value::Empty, Value::Empty) => Value::Empty,
        (Value::Builder(one), Value::Builder(two)) => Value::Builder(one.clone().or_else(|| two.clone())),
        _ => Value::Clean,
    }
}
