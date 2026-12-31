//! Prisma: every call of a model runs at once.
use super::clients::{Condition, items, transactions::level_in};
use crate::typescript::lost_updates::eval::Machine;
use crate::typescript::lost_updates::judge::Via;
use crate::typescript::lost_updates::value::{Client, Table, Value};
use std::rc::Rc;

impl Machine<'_> {
    pub fn prisma_client(&mut self, client: Rc<Client>, name: &str, values: Vec<Value>, at: u32) -> Value {
        let first = values.first().cloned().unwrap_or_default();
        match name {
            "$transaction" => match &first {
                Value::Function(_) => {
                    let level = level_in(values.get(1)).unwrap_or(client.level);
                    self.in_transaction(&client, level, &first)
                }
                _ => self.settle(first),
            },
            "$extends" if matches!(first, Value::Unknown | Value::Package(..)) => Value::Unknown,
            "$extends" => Value::Client(client),
            "$queryRaw" | "$executeRaw" => self.raw_statement(&client, &values, at),
            "$queryRawUnsafe" | "$executeRawUnsafe" => {
                let text = first.text().unwrap_or_default().to_string();
                self.statement_of(&client, &text, values.get(1..).unwrap_or_default(), at)
            }
            _ => Value::Unknown,
        }
    }

    pub fn prisma_method(&mut self, client: Rc<Client>, table: Rc<Table>, name: &str, values: Vec<Value>) -> Value {
        let arguments = values.first().cloned().unwrap_or_default();
        let mut condition = Condition::default();
        if let Some(filter) = arguments.get("where") {
            condition.object(filter);
        }
        match name {
            "findUnique" | "findFirst" | "findUniqueOrThrow" | "findFirstOrThrow" => {
                Value::Row(self.read(&client, Some(table), condition))
            }
            "findMany" => Value::Rows(self.read(&client, Some(table), condition)),
            "create" => self.fresh(&client, Some(table)),
            "update" | "updateMany" | "updateManyAndReturn" | "upsert" => {
                let data = arguments.get(if name == "upsert" { "update" } else { "data" }).cloned();
                let data = data.unwrap_or_default();
                let key = condition.key.clone();
                self.update(&client, &table.name, condition, &data, Via::Update);
                if name == "upsert"
                    && items(&data).is_empty()
                    && let Some(tx) = self.tx_of(&client)
                {
                    self.hold(tx, Some(table.name.clone()), key.clone());
                }
                let read = Condition {
                    key,
                    limits: Vec::new(),
                };
                let row = self.read(&client, Some(table), read);
                Value::Row(row)
            }
            _ => Value::Unknown,
        }
    }
}
