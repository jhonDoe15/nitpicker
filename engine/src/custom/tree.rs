//! A rule file read into a tree that remembers where each value was written. JSON is read by the same YAML 1.2
//! reader, which accepts every JSON document, so both formats report errors at the same places.
use serde::Deserialize;
use yaml_rust2::parser::{Event, MarkedEventReceiver, Parser};
use yaml_rust2::scanner::{Marker, TScalarStyle};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct At {
    pub line: usize,
    pub column: usize,
}

#[derive(Debug)]
pub enum Value {
    Text(String),
    /// A plain YAML scalar that is no text: a number, true, false or null.
    Typed(&'static str),
    List(Vec<Item>),
    Map(Vec<(String, At, Item)>),
}

#[derive(Debug)]
pub struct Item {
    pub at: At,
    pub value: Value,
}

impl Item {
    pub fn text(&self) -> Option<&str> {
        match &self.value {
            Value::Text(text) => Some(text),
            _ => None,
        }
    }

    pub fn describe(&self) -> &'static str {
        match self.value {
            Value::Text(_) => "a text",
            Value::Typed(kind) => kind,
            Value::List(_) => "a list",
            Value::Map(_) => "a map",
        }
    }
}

enum Open {
    List(At, Vec<Item>),
    Map(At, Vec<(String, At, Item)>, Option<(String, At)>),
}

#[derive(Default)]
struct Builder {
    open: Vec<Open>,
    documents: Vec<Item>,
    problems: Vec<(At, String)>,
}

fn at(mark: Marker) -> At {
    At {
        line: mark.line(),
        column: mark.col() + 1,
    }
}

impl Builder {
    fn finish(&mut self, item: Item) {
        match self.open.last_mut() {
            None => self.documents.push(item),
            Some(Open::List(_, items)) => items.push(item),
            Some(Open::Map(_, entries, key)) => match key.take() {
                Some((name, place)) => {
                    if entries.iter().any(|(seen, _, _)| *seen == name) {
                        self.problems.push((place, format!("`{name}` is written twice")));
                    }
                    entries.push((name, place, item));
                }
                None => {
                    if let Value::Text(name) = item.value {
                        *key = Some((name, item.at));
                    } else {
                        self.problems.push((item.at, "a key must be a text".into()));
                        *key = Some((String::new(), item.at));
                    }
                }
            },
        }
    }
}

impl MarkedEventReceiver for Builder {
    fn on_event(&mut self, event: Event, mark: Marker) {
        let place = at(mark);
        match event {
            Event::Scalar(text, style, ..) => {
                let value = match typed(&text).filter(|_| style == TScalarStyle::Plain) {
                    Some(kind) => Value::Typed(kind),
                    None => Value::Text(text),
                };
                self.finish(Item { at: place, value });
            }
            Event::SequenceStart(..) => self.open.push(Open::List(place, Vec::new())),
            Event::MappingStart(..) => self.open.push(Open::Map(place, Vec::new(), None)),
            Event::SequenceEnd | Event::MappingEnd => {
                let item = match self.open.pop() {
                    Some(Open::List(start, items)) => Item {
                        at: start,
                        value: Value::List(items),
                    },
                    Some(Open::Map(start, entries, _)) => Item {
                        at: entries.first().map_or(start, |(_, key, _)| *key),
                        value: Value::Map(entries),
                    },
                    None => return,
                };
                self.finish(item);
            }
            Event::Alias(_) => {
                self.problems.push((
                    place,
                    "aliases are not supported; name a matcher under `define` and use `ref`".into(),
                ));
                self.finish(Item {
                    at: place,
                    value: Value::Text(String::new()),
                });
            }
            _ => {}
        }
    }
}

fn typed(text: &str) -> Option<&'static str> {
    match text {
        "true" | "false" | "True" | "False" | "TRUE" | "FALSE" => Some("true or false (quote it to make it a text)"),
        "null" | "Null" | "NULL" | "~" => Some("null (quote it to make it a text)"),
        _ if text.parse::<f64>().is_ok()
            || text.starts_with("0x")
            || text.starts_with("0o")
            || matches!(text, ".inf" | "-.inf" | ".nan") =>
        {
            Some("a number (quote it to make it a text)")
        }
        _ => None,
    }
}

fn json_problem(text: &str) -> Option<(At, String)> {
    let mut reader = serde_json::Deserializer::from_str(text);
    reader.disable_recursion_limit();
    let error = serde_json::Value::deserialize(&mut reader)
        .and_then(|_| reader.end())
        .err()?;
    let message = error.to_string();
    let message = message.split(" at line ").next().unwrap_or_default();
    let line = text.lines().nth(error.line().saturating_sub(1)).unwrap_or_default();
    let column = line
        .char_indices()
        .take_while(|(offset, _)| *offset < error.column().saturating_sub(1))
        .count()
        + 1;
    Some((
        At {
            line: error.line(),
            column,
        },
        format!("not valid JSON: {message}"),
    ))
}

/// The one document of a rule file and the problems that still let the rest be checked, or the place and reason
/// it cannot be read. A `.json` file must be JSON too, which YAML is more lenient than.
pub fn read(text: &str, json: bool) -> Result<(Item, Vec<(At, String)>), (At, String)> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    if let Some(problem) = json.then(|| json_problem(text)).flatten() {
        return Err(problem);
    }
    let mut builder = Builder::default();
    if let Err(error) = Parser::new_from_str(text).load(&mut builder, true) {
        let mark = error.marker();
        return Err((at(*mark), error.info().to_string()));
    }
    let mut documents = builder.documents.into_iter();
    match (documents.next(), documents.next()) {
        (Some(document), None) => Ok((document, builder.problems)),
        (None, _) => Err((
            At { line: 1, column: 1 },
            "the file is empty; it must hold one rule".into(),
        )),
        (Some(_), Some(second)) => Err((
            second.at,
            "a rule file holds one rule; put each rule in its own file".into(),
        )),
    }
}
