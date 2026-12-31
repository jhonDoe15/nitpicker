use super::{Frame, Machine};
use crate::typescript::stored_secrets::value::{Id, Object, Value};
use crate::typescript::syntax::{Entry, Kind, Node};

/// A record while its entries are read.
#[derive(Default)]
struct Built {
    fields: Vec<(String, Value)>,
    spreads: Vec<Value>,
    open: bool,
}

impl Built {
    fn replace(&mut self, more: Vec<(String, Value)>) {
        for (name, value) in more {
            self.fields.retain(|(known, _)| *known != name);
            self.fields.push((name, value));
        }
    }
}

fn literal(kind: &Kind) -> Value {
    match kind {
        Kind::Number(number) if *number == 0.0 => Value::Empty,
        Kind::Null => Value::Empty,
        Kind::Text(text) if text.is_empty() => Value::Empty,
        Kind::Text(text) => Value::text(text),
        Kind::Bool(flag) => Value::Flag(*flag),
        _ => Value::Unknown,
    }
}

impl Machine<'_> {
    fn object(&mut self, frame: &mut Frame, entries: &[Entry]) -> Value {
        let mut built = Built::default();
        for entry in entries {
            let value = self.eval(frame, &entry.value);
            match &entry.key {
                Some(key) => self.keyed(&mut built, key, value),
                None => built.open |= !self.spread(&value, &mut built),
            }
        }
        let record = self.heap.add(Object::Record {
            fields: built.fields,
            spreads: built.spreads,
            open: built.open,
        });
        if ["providers", "callbacks"]
            .iter()
            .all(|key| self.entry(&record, key).is_some())
        {
            self.facts.sessions.push(record.clone());
        }
        record
    }

    fn keyed(&mut self, built: &mut Built, key: &str, value: Value) {
        built.fields.retain(|(name, _)| name != key);
        for spread in &built.spreads {
            self.drop_column(spread, key);
        }
        built.fields.push((key.to_string(), value));
    }

    /// Copies what is spread into a record; `false` when it cannot be read.
    fn spread(&mut self, value: &Value, built: &mut Built) -> bool {
        let mut readable = false;
        for one in value.each() {
            readable |= self.spread_one(&one, built);
        }
        readable
    }

    fn spread_one(&mut self, one: &Value, built: &mut Built) -> bool {
        match one {
            Value::Ref(id) => self.spread_object(*id, built),
            value => matches!(value, Value::Empty),
        }
    }

    fn spread_object(&mut self, id: Id, built: &mut Built) -> bool {
        match self.heap.get(id).clone() {
            Object::Record { fields, spreads, open } => {
                built.replace(fields);
                for spread in spreads {
                    let copy = self.copy(&spread, false, 0);
                    built.spreads.push(copy);
                }
                !open
            }
            Object::Row(_) => {
                let copy = self.copy(&Value::Ref(id), false, 0);
                built.spreads.push(copy);
                true
            }
            _ => false,
        }
    }

    fn array(&mut self, frame: &mut Frame, nodes: &[Node]) -> Value {
        let items = nodes.iter().map(|node| match &node.kind {
            Kind::Spread(inner) => {
                let value = self.eval(frame, inner);
                self.item(&value)
            }
            _ => self.eval(frame, node),
        });
        let items: Vec<Value> = items.collect();
        self.heap.add(Object::Tuple(items))
    }

    pub fn eval(&mut self, frame: &mut Frame, node: &Node) -> Value {
        self.steps += 1;
        if self.steps > super::STEPS {
            return Value::Unknown;
        }
        match &node.kind {
            Kind::Name(name) if name == "undefined" => Value::Empty,
            Kind::Name(name) => self.lookup(frame, name),
            Kind::This => frame.this.clone().unwrap_or(Value::Unknown),
            Kind::Member(..) | Kind::Index(..) => self.accessed(frame, node),
            Kind::Call(callee, arguments) => self.call(frame, callee, arguments),
            Kind::New(callee, arguments) => self.construct(frame, callee, arguments),
            Kind::Spread(inner) | Kind::Await(inner) => self.eval(frame, inner),
            Kind::Logical(..) | Kind::Choice(..) => self.either(frame, node),
            Kind::Number(_) | Kind::Null | Kind::Text(_) | Kind::Bool(_) => literal(&node.kind),
            _ => self.other(frame, node),
        }
    }

    fn other(&mut self, frame: &mut Frame, node: &Node) -> Value {
        match &node.kind {
            Kind::Object(entries) => self.object(frame, entries),
            Kind::Array(nodes) => self.array(frame, nodes),
            Kind::Element(element) => self.markup(frame, element),
            Kind::Function(function) => frame.closure(function.clone()),
            Kind::Assign(target, operator, value) => self.write(frame, (target, operator), value),
            Kind::Delete(target) => {
                self.delete(frame, target);
                Value::Unknown
            }
            Kind::Many(nodes) => nodes.iter().fold(Value::Unknown, |_, node| self.eval(frame, node)),
            Kind::Template(..) | Kind::Tagged(..) => self.template(frame, node),
            _ => self.computed(frame, node),
        }
    }

    fn accessed(&mut self, frame: &mut Frame, node: &Node) -> Value {
        match &node.kind {
            Kind::Member(object, name) => {
                let object = self.eval(frame, object);
                self.member(&object, name)
            }
            Kind::Index(object, index) => {
                let object = self.eval(frame, object);
                let index = self.eval(frame, index);
                self.index(&object, &index)
            }
            _ => Value::Unknown,
        }
    }

    /// `a || b` and `a ? b : c` may be either side.
    fn either(&mut self, frame: &mut Frame, node: &Node) -> Value {
        let (one, other) = match &node.kind {
            Kind::Logical(one, other) => (one, other),
            Kind::Choice(test, one, other) => {
                self.eval(frame, test);
                (one, other)
            }
            _ => return Value::Unknown,
        };
        let one = self.eval(frame, one);
        let other = self.eval(frame, other);
        Value::union(one, other)
    }

    fn template(&mut self, frame: &mut Frame, node: &Node) -> Value {
        let (Kind::Template(texts, holes) | Kind::Tagged(_, texts, holes)) = &node.kind else {
            return Value::Unknown;
        };
        for hole in holes {
            self.eval(frame, hole);
        }
        Value::text(&texts.join("?"))
    }

    /// What computes a new value: its parts run, and nothing of them is kept.
    fn computed(&mut self, frame: &mut Frame, node: &Node) -> Value {
        match &node.kind {
            Kind::Binary(_, one, other) => {
                self.eval(frame, one);
                self.eval(frame, other);
            }
            Kind::Negated(inner) | Kind::Step(inner, _) => {
                self.eval(frame, inner);
            }
            _ => {}
        }
        Value::Unknown
    }

    /// The rows a value may be.
    pub fn rows(&self, value: &Value) -> Vec<Id> {
        let each = value.each().into_iter().filter_map(|one| match one {
            Value::Ref(id) if matches!(self.heap.get(id), Object::Row(_)) => Some(id),
            _ => None,
        });
        each.collect()
    }
}
