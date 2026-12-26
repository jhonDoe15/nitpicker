use crate::rust::rules::per_item::batch::Statement;
use crate::rust::rules::support::{View, callee};

pub fn shape(view: &View, call: u32) -> Option<Statement> {
    match callee(view, call)? {
        "get" => Some(Statement::Lookup),
        "set" => Some(Statement::Insert),
        "del" => Some(Statement::Change),
        _ => None,
    }
}

pub fn plain(view: &View, call: u32) -> Option<String> {
    let written = match shape(view, call)? {
        Statement::Lookup => "select value from redis",
        Statement::Insert => "insert into redis",
        Statement::Change => "delete from redis",
    };
    Some(written.to_string())
}
