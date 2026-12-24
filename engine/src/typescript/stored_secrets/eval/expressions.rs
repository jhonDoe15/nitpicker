use super::{Frame, Machine};
use crate::typescript::stored_secrets::value::{Id, Object, Value};
use crate::typescript::syntax::{Entry, Kind, Node};

impl Machine<'_> {
    fn object(&mut self, frame: &mut Frame, entries: &[Entry]) -> Value {
        let (mut fields, mut spreads, mut open) = (Vec::new(), Vec::new(), false);
        for entry in entries {
            let value = self.eval(frame, &entry.value);
            match &entry.key {
                Some(key) => {
                    fields.retain(|(name, _): &(String, Value)| name != key);
                    spreads.iter().for_each(|spread| self.drop_column(spread, key));
                    fields.push((key.clone(), value));
                }
                None => open |= !self.spread(&value, &mut fields, &mut spreads),
            }
        }
        let record = self.heap.add(Object::Record { fields, spreads, open });
        if ["providers", "callbacks"]
            .iter()
            .all(|key| self.entry(&record, key).is_some())
        {
            self.facts.sessions.push(record.clone());
        }
        record
    }

    /// Copies what is spread into a record; `false` when it cannot be read.
    fn spread(&mut self, value: &Value, fields: &mut Vec<(String, Value)>, spreads: &mut Vec<Value>) -> bool {
        let mut readable = false;
        for one in value.each() {
            match &one {
                Value::Ref(id) => match self.heap.get(*id).clone() {
                    Object::Record {
                        fields: more,
                        spreads: inner,
                        open,
                    } => {
                        for (name, value) in more {
                            fields.retain(|(known, _)| *known != name);
                            fields.push((name, value));
                        }
                        for spread in inner {
                            let copy = self.copy(&spread, false, 0);
                            spreads.push(copy);
                        }
                        readable |= !open;
                    }
                    Object::Row(_) => {
                        let copy = self.copy(&one, false, 0);
                        spreads.push(copy);
                        readable = true;
                    }
                    _ => {}
                },
                Value::Empty => readable = true,
                _ => {}
            }
        }
        readable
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
            Kind::Member(object, name) => {
                let object = self.eval(frame, object);
                self.member(&object, name)
            }
            Kind::Index(object, index) => {
                let object = self.eval(frame, object);
                let index = self.eval(frame, index);
                self.index(&object, &index)
            }
            Kind::Call(callee, arguments) => self.call(frame, callee, arguments, node.at),
            Kind::New(callee, arguments) => self.construct(frame, callee, arguments),
            Kind::Number(number) if *number == 0.0 => Value::Empty,
            Kind::Number(_) => Value::Unknown,
            Kind::Null => Value::Empty,
            Kind::Text(text) if text.is_empty() => Value::Empty,
            Kind::Text(text) => Value::text(text),
            Kind::Bool(flag) => Value::Flag(*flag),
            Kind::Template(texts, holes) => {
                holes.iter().for_each(|hole| {
                    self.eval(frame, hole);
                });
                Value::text(&texts.join("?"))
            }
            Kind::Tagged(_, texts, holes) => {
                holes.iter().for_each(|hole| {
                    self.eval(frame, hole);
                });
                Value::text(&texts.join("?"))
            }
            Kind::Object(entries) => self.object(frame, entries),
            Kind::Array(nodes) => self.array(frame, nodes),
            Kind::Spread(inner) | Kind::Await(inner) => self.eval(frame, inner),
            Kind::Binary(_, one, other) => {
                self.eval(frame, one);
                self.eval(frame, other);
                Value::Unknown
            }
            Kind::Logical(one, other) => {
                let one = self.eval(frame, one);
                let other = self.eval(frame, other);
                Value::union(one, other)
            }
            Kind::Choice(test, one, other) => {
                self.eval(frame, test);
                let one = self.eval(frame, one);
                let other = self.eval(frame, other);
                Value::union(one, other)
            }
            Kind::Negated(inner) => {
                self.eval(frame, inner);
                Value::Unknown
            }
            Kind::Delete(target) => {
                self.delete(frame, target);
                Value::Unknown
            }
            Kind::Element(element) => self.markup(frame, element),
            Kind::Function(function) => self.closure(function.clone(), frame),
            Kind::Assign(target, operator, value) => self.write(frame, target, operator, value),
            Kind::Step(target, _) => {
                self.eval(frame, target);
                Value::Unknown
            }
            Kind::Many(nodes) => nodes.iter().fold(Value::Unknown, |_, node| self.eval(frame, node)),
            Kind::Unknown => Value::Unknown,
        }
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
