pub mod names;
pub mod sums;

use std::rc::Rc;
use std::sync::Arc;

const MOST_WAYS: usize = 8;
const MOST_STEPS: usize = 64;
const MOST_PARTS: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Value {
    Unknown,
    Nothing,
    Int(i64),
    Text(Arc<str>),
    Class(Arc<str>),
    Constant(Arc<str>),
    Place(usize, usize),
    Parameter(u32),
    Made(usize),
    Row(usize),
    Number(usize),
    Field(Rc<Value>, Arc<str>),
    Item(Rc<Value>, Rc<Value>),
    Function(usize),
    Math(Rc<Math>),
    Any(Vec<Value>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Step {
    Add,
    Subtract,
    Scale,
}

#[derive(Debug, PartialEq, Eq, Hash)]
pub struct Math {
    pub step: Step,
    pub left: Value,
    pub right: Value,
    pub frame: usize,
    steps: usize,
}

impl Value {
    pub fn any(ways: impl IntoIterator<Item = Value>) -> Value {
        let mut found: Vec<Value> = Vec::new();
        for way in ways {
            let parts = if let Value::Any(parts) = way { parts } else { vec![way] };
            for part in parts {
                if !found.contains(&part) {
                    found.push(part);
                }
            }
        }
        match found.len() {
            0 => Value::Unknown,
            1 => found.remove(0),
            2..=MOST_WAYS => Value::Any(found),
            _ => Value::Unknown,
        }
    }

    pub fn ways(&self) -> &[Value] {
        if let Value::Any(ways) = self {
            ways
        } else {
            std::slice::from_ref(self)
        }
    }

    pub fn field(&self, name: &str) -> Value {
        Value::Field(Rc::new(self.clone()), Arc::from(name)).unless_too_large()
    }

    fn unless_too_large(self) -> Value {
        if self.parts_left(MOST_PARTS).is_some() {
            self
        } else {
            Value::Unknown
        }
    }

    fn parts_left(&self, most: usize) -> Option<usize> {
        let most = most.checked_sub(1)?;
        match self {
            Value::Field(inner, _) => inner.parts_left(most),
            Value::Item(inner, place) => place.parts_left(inner.parts_left(most)?),
            Value::Math(math) => math.right.parts_left(math.left.parts_left(most)?),
            Value::Any(ways) => ways.iter().try_fold(most, |most, way| way.parts_left(most)),
            _ => Some(most),
        }
    }

    pub fn item(&self, place: &Value) -> Value {
        let one = |way: &Value| match way {
            Value::Unknown | Value::Nothing => way.clone(),
            other => Value::Item(Rc::new(other.clone()), Rc::new(place.clone())).unless_too_large(),
        };
        Value::any(self.ways().iter().map(one))
    }

    pub fn math(step: Step, left: Value, right: Value, frame: usize) -> Value {
        let steps = left.steps() + right.steps() + 1;
        if steps > MOST_STEPS {
            return Value::Unknown;
        }
        Value::Math(Rc::new(Math {
            step,
            left,
            right,
            frame,
            steps,
        }))
    }

    fn steps(&self) -> usize {
        match self {
            Value::Math(math) => math.steps,
            Value::Any(ways) => ways.iter().map(Value::steps).sum(),
            _ => 0,
        }
    }

    pub fn has_a_sum(&self) -> bool {
        self.steps() > 0
    }

    pub fn is_key(&self) -> bool {
        !matches!(
            self,
            Value::Unknown | Value::Nothing | Value::Any(_) | Value::Function(_)
        )
    }

    pub fn meets(&self, other: &Value) -> bool {
        self.ways().iter().any(|way| way.is_key() && other.ways().contains(way))
    }

    pub fn comes_from(&self, read: usize) -> bool {
        match self {
            Value::Any(ways) => ways.iter().any(|way| way.comes_from(read)),
            Value::Math(math) => math.left.comes_from(read) || math.right.comes_from(read),
            Value::Row(row) | Value::Number(row) => *row == read,
            Value::Field(inner, _) => inner.comes_from(read),
            Value::Item(inner, place) => inner.comes_from(read) || place.comes_from(read),
            _ => false,
        }
    }

    pub fn row(&self) -> Option<usize> {
        match self {
            Value::Row(read) => Some(*read),
            Value::Field(inner, _) | Value::Item(inner, _) => inner.row(),
            _ => None,
        }
    }

    pub fn holds(&self, part: &Value) -> bool {
        self == part
            || match self {
                Value::Any(ways) => ways.iter().any(|way| way.holds(part)),
                Value::Math(math) => math.left.holds(part) || math.right.holds(part),
                Value::Field(inner, _) => inner.holds(part),
                Value::Item(inner, place) => inner.holds(part) || place.holds(part),
                _ => false,
            }
    }
}
