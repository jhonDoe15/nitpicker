//! What an expression is worth once a read has failed.
use crate::typescript::failures::signs::empty::Empty;

#[derive(Clone, PartialEq, Debug)]
pub enum Kind {
    Unknown,
    Empty(Empty),
    True,
    Zero,
    /// One value for each promise of a `Promise.all([..])`.
    Several(Vec<Value>),
}

/// How a value was made from the empty one, which a store then takes for everything there is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Rebuilt {
    List,
    Object,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Value {
    pub kind: Kind,
    /// It is what it is because the read failed.
    pub own: bool,
    pub rebuilt: Option<Rebuilt>,
    /// The event that made it.
    pub made: Option<usize>,
    /// It was picked because nothing was found: `sessions ? undefined : 'Could not load'`.
    pub tells: bool,
    /// An optional chain ended early.
    pub is_cut: bool,
}

impl Value {
    pub fn unknown() -> Value {
        Value::of(Kind::Unknown, false)
    }

    pub fn of(kind: Kind, own: bool) -> Value {
        Value {
            kind,
            own,
            rebuilt: None,
            made: None,
            tells: false,
            is_cut: false,
        }
    }

    pub fn empty(empty: Empty, own: bool) -> Value {
        Value::of(Kind::Empty(empty), own)
    }

    pub fn flag(flag: bool, own: bool) -> Value {
        Value::of(if flag { Kind::True } else { Kind::Empty(Empty::False) }, own)
    }

    pub fn rebuilt(rebuilt: Rebuilt) -> Value {
        Value {
            rebuilt: Some(rebuilt),
            ..Value::unknown()
        }
    }

    pub fn is_missing(&self) -> bool {
        matches!(self.kind, Kind::Empty(Empty::Undefined | Empty::Null))
    }

    pub fn is_missing_own(&self) -> bool {
        self.own && self.is_missing()
    }

    pub fn is_own_list(&self) -> bool {
        self.own && self.is_list()
    }

    pub fn is_list(&self) -> bool {
        self.kind == Kind::Empty(Empty::List)
    }

    /// The empty value of the failed read itself.
    pub fn own_empty(&self) -> Option<&Empty> {
        match &self.kind {
            Kind::Empty(empty) if self.own => Some(empty),
            _ => None,
        }
    }

    pub fn truth(&self) -> Option<bool> {
        match &self.kind {
            Kind::Unknown => None,
            Kind::Empty(empty) => Some(matches!(empty, Empty::List | Empty::Object(_))),
            Kind::Zero => Some(false),
            Kind::True | Kind::Several(_) => Some(true),
        }
    }

    /// A member of the value, for one that has members.
    pub fn member(&self, name: &str) -> Value {
        let kind = match &self.kind {
            Kind::Empty(Empty::List) if name == "length" || name == "size" => Kind::Zero,
            Kind::Empty(Empty::Object(members)) => match members.iter().find(|(member, _)| member == name) {
                Some((_, Some(empty))) => Kind::Empty(empty.clone()),
                Some((_, None)) => Kind::Zero,
                None => Kind::Empty(Empty::Undefined),
            },
            Kind::Empty(Empty::List) => Kind::Unknown,
            Kind::Empty(_) | Kind::Zero | Kind::True => Kind::Empty(Empty::Undefined),
            Kind::Unknown | Kind::Several(_) => Kind::Unknown,
        };
        let own = self.own && kind != Kind::Unknown;
        Value {
            made: self.made,
            ..Value::of(kind, own)
        }
    }

    /// What is left when two ways through the code meet.
    pub fn joined(&self, other: &Value) -> Value {
        if self == other { self.clone() } else { Value::unknown() }
    }
}
