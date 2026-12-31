use super::Machine;
use crate::typescript::lost_updates::value::{Item, Value};
use crate::typescript::syntax::{Element, Entry, Kind, Node};
use std::rc::Rc;

const MAX_ITEMS: usize = 256;

fn literal(kind: &Kind) -> Value {
    match kind {
        Kind::Number(number) => Value::Number(*number),
        Kind::Bool(truth) => Value::Bool(*truth),
        Kind::Text(text) => Value::Text(text.as_str().into()),
        _ => Value::Unknown,
    }
}

impl Machine<'_> {
    /// The items of an array, with those of a spread list among them and no more than a list is followed for.
    fn listed(&mut self, items: &[Node]) -> Vec<Value> {
        let mut found = Vec::new();
        for item in items {
            match (&item.kind, self.eval(item)) {
                (Kind::Spread(_), Value::List(spread)) => found.extend(spread.iter().cloned()),
                (_, value) => found.push(value),
            }
            found.truncate(MAX_ITEMS);
        }
        found
    }

    pub fn eval(&mut self, node: &Node) -> Value {
        match &node.kind {
            Kind::Name(name) if name == "undefined" => Value::Unknown,
            Kind::Name(name) => self.lookup(name),
            Kind::This => self.this.clone(),
            Kind::Template(texts, holes) => self.template(texts, holes),
            Kind::Tagged(tag, texts, holes) => self.tagged(node.at, tag, texts, holes),
            Kind::Member(object, name) => {
                let value = self.eval(object);
                self.member(value, name, object)
            }
            Kind::Index(object, index) => {
                let value = self.eval(object);
                let key = self.eval(index);
                self.index(value, &key, &position(index), object)
            }
            Kind::Call(callee, arguments) => self.call(node.at, callee, arguments),
            Kind::New(callee, arguments) => self.construct(callee, arguments),
            Kind::Object(entries) => self.object(entries),
            Kind::Array(items) => Value::List(Rc::new(self.listed(items))),
            Kind::Spread(inner) => self.eval(inner),
            Kind::Binary(operator, left, right) => {
                let left = self.eval(left);
                let right = self.eval(right);
                self.binary(operator, left, right)
            }
            Kind::Logical(left, right) => {
                let left = self.eval(left);
                let right = self.eval(right);
                self.either(left, right)
            }
            Kind::Choice(test, then, other) => {
                self.eval(test);
                let then = self.eval(then);
                let other = self.eval(other);
                self.either(then, other)
            }
            Kind::Negated(inner) | Kind::Delete(inner) => {
                self.eval(inner);
                Value::Unknown
            }
            Kind::Await(inner) => {
                let value = self.eval(inner);
                self.settle(value)
            }
            Kind::Function(function) => self.closure(function.clone()),
            Kind::Assign(target, operator, value) => {
                let value = self.eval(value);
                self.assign(node.at, target, operator, value)
            }
            Kind::Step(target, operator) => {
                let operator = if *operator == "++" { "+=" } else { "-=" };
                self.assign(node.at, target, operator, Value::Number(1.0))
            }
            Kind::Element(element) => self.markup(element),
            Kind::Many(nodes) => self.sequence(nodes),
            Kind::Number(_) | Kind::Bool(_) | Kind::Text(_) | Kind::Null | Kind::Unknown => literal(&node.kind),
        }
    }

    /// The handlers of an element and of what stands in it.
    fn markup(&mut self, element: &Element) -> Value {
        let given = element.attributes.iter().map(|(_, value)| value);
        for node in given.chain(&element.children) {
            let value = self.eval(node);
            self.run_handler(value);
        }
        Value::Unknown
    }

    fn sequence(&mut self, nodes: &[Node]) -> Value {
        nodes.iter().fold(Value::Unknown, |_, node| {
            let value = self.eval(node);
            self.run_handler(value)
        })
    }

    /// A function that markup hands to the browser runs when the browser calls it.
    fn run_handler(&mut self, value: Value) -> Value {
        if let Value::Function(closure) = &value {
            let arguments = self.inputs(&closure.function.clone(), "event");
            self.invoke(closure, arguments);
        }
        value
    }

    fn template(&mut self, texts: &[String], holes: &[Node]) -> Value {
        let holes: Vec<Value> = holes.iter().map(|hole| self.eval(hole)).collect();
        if holes.is_empty() {
            return Value::Text(texts.concat().into());
        }
        Value::Sql(texts.join("\u{1}").into(), Rc::new(holes))
    }

    pub fn object(&mut self, entries: &[Entry]) -> Value {
        let mut items: Vec<Item> = Vec::new();
        for entry in entries {
            let value = self.eval(&entry.value);
            match &entry.key {
                Some(key) => {
                    let value = if key == "set" {
                        value
                    } else {
                        self.placed(value, entry.at, false)
                    };
                    items.retain(|item| *item.key != **key);
                    items.push(Item {
                        key: key.as_str().into(),
                        value,
                        at: entry.at,
                    });
                }
                None => self.spread(value, &mut items),
            }
        }
        Value::Object(Rc::new(items))
    }

    fn spread(&mut self, value: Value, items: &mut Vec<Item>) {
        match value {
            Value::Object(other) => {
                for item in other.iter() {
                    items.retain(|known| known.key != item.key);
                    items.push(item.clone());
                }
            }
            Value::Row(row) | Value::Rows(row) => items.push(Item {
                key: "...".into(),
                value: Value::Row(row),
                at: 0,
            }),
            _ => {}
        }
    }
}

/// How an index is written, to tell the entries of a list apart.
fn position(node: &Node) -> String {
    match &node.kind {
        Kind::Number(number) => number.to_string(),
        Kind::Name(name) | Kind::Text(name) => name.clone(),
        Kind::Member(object, name) => format!("{}.{name}", position(object)),
        Kind::Binary(operator, left, right) => format!("{}{operator}{}", position(left), position(right)),
        _ => format!("?{}", node.at),
    }
}
