//! Calls that a database is asked through, known by the chain of names.
use super::MethodCall;
use crate::typescript::stored_secrets::eval::{Frame, Machine};
use crate::typescript::stored_secrets::state::query::{OPERATIONS, Site, written};
use crate::typescript::stored_secrets::value::{Builder, Client, Value};
use crate::typescript::syntax::{Kind, Node};
use std::sync::Arc;

const DATABASES: &[&str] = &["prisma", "db", "database", "prismaClient", "tx"];

fn is_sql(call: &MethodCall) -> bool {
    matches!(call.name, "query" | "execute")
        && matches!(
            call.object.last_name(),
            "pool" | "client" | "db" | "connection" | "conn"
        )
}

fn starts_statement(call: &MethodCall) -> bool {
    DATABASES.contains(&call.object.last_name())
        && matches!(call.name, "select" | "selectDistinct" | "insert" | "update" | "delete")
}

/// The start of `db.select()`, `db.insert(table)` and the like.
fn drizzle_start(name: &str, arguments: &[Value], query: &str) -> Option<Value> {
    let first = arguments.first();
    let builder = |table: Option<String>, selection: Option<Value>| {
        Value::Builder(Arc::new(Builder {
            table,
            selection,
            query: query.to_string(),
        }))
    };
    match name {
        "select" | "selectDistinct" => Some(builder(None, first.cloned())),
        "insert" | "update" | "delete" => match first {
            Some(Value::Model(table)) => Some(builder(Some(table.clone()), None)),
            _ => None,
        },
        _ => None,
    }
}

impl Machine<'_> {
    pub(super) fn database_call(&mut self, frame: &mut Frame, call: &MethodCall) -> Option<Value> {
        if let Kind::Member(base, table) = &call.object.kind
            && let Some(found) = self.table_call(frame, call, (base, table))
        {
            return Some(found);
        }
        if is_sql(call) {
            return Some(self.raw_sql(frame, call));
        }
        if starts_statement(call) {
            let arguments = self.arguments(frame, call.nodes);
            return drizzle_start(call.name, &arguments, &written(call.callee));
        }
        self.named_call(frame, call)
    }

    fn options(&mut self, frame: &mut Frame, nodes: &[Node]) -> Value {
        self.arguments(frame, nodes).into_iter().next().unwrap_or(Value::Empty)
    }

    /// `db.query.users.findMany()` of Drizzle and `prisma.user.findMany()`.
    fn table_call(&mut self, frame: &mut Frame, call: &MethodCall, (base, table): (&Node, &str)) -> Option<Value> {
        let site = Site::new(&written(call.callee), frame.module);
        if let Kind::Member(db, middle) = &base.kind
            && middle == "query"
            && matches!(call.name, "findMany" | "findFirst")
            && DATABASES.contains(&db.last_name())
        {
            let options = self.options(frame, call.nodes);
            return Some(self.drizzle_relational((table, call.name == "findMany"), &options, &site));
        }
        if !OPERATIONS.contains(&call.name) {
            return None;
        }
        let client = self.eval(frame, base);
        let prisma = match &client {
            Value::Client(Client::Prisma(_)) => true,
            Value::Client(_) | Value::Model(_) | Value::Ref(_) => false,
            _ => DATABASES.contains(&base.last_name()),
        };
        if !prisma {
            return None;
        }
        let options = self.options(frame, call.nodes);
        let asked = (&client, table, call.name);
        Some(self.prisma_query(asked, &options, &site))
    }

    fn raw_sql(&mut self, frame: &mut Frame, call: &MethodCall) -> Value {
        let arguments = self.arguments(frame, call.nodes);
        let Some(Value::Text(sql)) = arguments.first() else {
            return Value::Unknown;
        };
        let sql = sql.to_string();
        self.sql(&sql, &Site::new(&written(call.callee), frame.module))
    }

    fn named_call(&mut self, frame: &mut Frame, call: &MethodCall) -> Option<Value> {
        match call.name {
            "innerJoin" | "leftJoin" | "rightJoin" | "fullJoin" => self.join_call(frame, call),
            "getRepository" => {
                let arguments = self.arguments(frame, call.nodes);
                match arguments.first() {
                    Some(Value::Class(class, _)) => Some(Value::Client(Client::Repository(class.name.clone()))),
                    _ => None,
                }
            }
            "$transaction" => {
                let arguments = self.arguments(frame, call.nodes);
                Some(arguments.into_iter().next().unwrap_or(Value::Unknown))
            }
            "$extends" => {
                let client = self.eval(frame, call.object);
                let arguments = self.arguments(frame, call.nodes);
                Some(self.prisma_extended(&client, arguments.first().unwrap_or(&Value::Unknown)))
            }
            _ => None,
        }
    }

    fn join_call(&mut self, frame: &mut Frame, call: &MethodCall) -> Option<Value> {
        let receiver = self.eval(frame, call.object);
        let arguments = self.arguments(frame, call.nodes);
        match (&receiver, arguments.first()) {
            (Value::Ref(_), Some(Value::Model(table))) => {
                let site = Site::new(&written(call.callee), frame.module);
                Some(self.drizzle_join(&receiver, table, &site))
            }
            _ => None,
        }
    }
}
