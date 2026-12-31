//! Transactions: how they are opened, at which level, and by which decorator.
use crate::typescript::lost_updates::eval::Machine;
use crate::typescript::lost_updates::ir::{Kind, Node};
use crate::typescript::lost_updates::names::is_lock;
use crate::typescript::lost_updates::value::rows::Transaction;
use crate::typescript::lost_updates::value::{Client, Level, Value};
use std::rc::Rc;

pub fn level_named(name: &str) -> Level {
    let name = name.to_lowercase().replace([' ', '_', '-'], "");
    match name.as_str() {
        "serializable" => Level::Serializable,
        "repeatableread" | "snapshot" => Level::Repeatable,
        "readcommitted" | "readuncommitted" => Level::ReadCommitted,
        _ => Level::Unseen,
    }
}

/// The level a value names; a value the code does not show is unseen.
pub fn level_of(value: &Value) -> Level {
    match value {
        Value::Text(name) => level_named(name),
        Value::Package(_, path) => level_named(path.rsplit('.').next().unwrap_or_default()),
        _ => Level::Unseen,
    }
}

/// The level of an options object, or the client's own where none is given.
pub fn level_in(options: Option<&Value>) -> Option<Level> {
    options?.get("isolationLevel").map(level_of)
}

pub struct Saved {
    ambient: Option<usize>,
}

impl Machine<'_> {
    pub fn begin(&mut self, level: Level) -> usize {
        self.transactions.push(Transaction { level });
        self.transactions.len() - 1
    }

    /// Runs the callback of a transaction with a handle of it.
    pub fn in_transaction(&mut self, client: &Client, level: Level, callback: &Value) -> Value {
        let tx = self.begin(level);
        let handle = Value::Client(Rc::new(Client {
            tx: Some(tx),
            ..client.clone()
        }));
        self.within(tx, callback, vec![handle])
    }

    pub fn within(&mut self, tx: usize, callback: &Value, arguments: Vec<Value>) -> Value {
        let Value::Function(closure) = callback else {
            return Value::Unknown;
        };
        let outer = self.ambient.replace(tx);
        let found = self.invoke(closure, arguments);
        let found = self.settle(found);
        self.ambient = outer;
        found
    }

    /// What the decorators of a method put around it.
    pub fn decorated(&mut self, decorators: &[Node]) -> Saved {
        let saved = Saved { ambient: self.ambient };
        for decorator in decorators {
            let (callee, arguments) = match &decorator.kind {
                Kind::Call(callee, arguments) => (&**callee, arguments.as_slice()),
                _ => (decorator, &[][..]),
            };
            let name = match &callee.kind {
                Kind::Name(name) | Kind::Member(_, name) => name.clone(),
                _ => continue,
            };
            if name == "Transactional" {
                let found = self.eval(callee);
                let known = matches!(&found, Value::Package(source, _)
                    if &**source == "typeorm-transactional" || source.starts_with("@nestjs-cls/"));
                let options = arguments.first().map(|options| self.eval(options));
                if !known {
                    self.locked += 1;
                    continue;
                }
                let level = level_in(options.as_ref()).unwrap_or(Level::Default);
                if self.ambient.is_none() {
                    self.ambient = Some(self.begin(level));
                }
            } else if is_lock(&name) {
                self.locked += 1;
            }
        }
        saved
    }

    pub fn undecorate(&mut self, saved: Saved) {
        self.ambient = saved.ambient;
    }
}
