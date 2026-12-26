pub mod patterns;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum What {
    Failed,
    Reason,
    Raised,
    Empty,
    Full,
    Built,
    Unsure,
    Other,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Value {
    pub what: What,
    pub due: bool,
}

pub const OTHER: Value = Value {
    what: What::Other,
    due: false,
};

impl Value {
    pub fn is_due_failure(&self) -> bool {
        matches!(self.what, What::Failed | What::Reason | What::Raised) && self.due
    }

    pub fn due(what: What) -> Value {
        Value { what, due: true }
    }

    pub fn plain(what: What) -> Value {
        Value { what, due: false }
    }

    pub fn is(self, what: What) -> bool {
        self.what == what && self.due
    }

    pub fn not(self) -> Value {
        let what = match self.what {
            What::Empty => What::Full,
            What::Full => What::Empty,
            What::Unsure => What::Unsure,
            _ => What::Other,
        };
        Value {
            what,
            due: self.due && what != What::Other,
        }
    }

    pub fn merged(self, other: Value) -> Value {
        match (self, other) {
            (one, two) if one == two => one,
            (one, two) if one.what == two.what => Value { due: true, ..one },
            (one, _) | (_, one) if one.is(What::Failed) || one.is(What::Reason) || one.is(What::Built) => one,
            _ => OTHER,
        }
    }

    pub fn both(self, other: Value) -> Value {
        match (self, other) {
            (one, _) | (_, one) if one.is(What::Empty) => one,
            (one, two) if one.is(What::Full) && two.is(What::Full) => one,
            (one, _) | (_, one) if one.is(What::Full) || one.is(What::Unsure) => Value::due(What::Unsure),
            _ => OTHER,
        }
    }

    pub fn either(self, other: Value) -> Value {
        match (self, other) {
            (one, _) | (_, one) if one.is(What::Full) => one,
            (one, two) if one.is(What::Empty) && two.is(What::Empty) => one,
            _ => OTHER,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fits {
    Yes,
    No,
    Maybe,
}
