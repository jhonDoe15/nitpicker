wit_bindgen::generate!({ path: "../../../../wit", world: "plugin" });

use exports::nitpicker::rule::rule::{Guest, Report};
use nitpicker::rule::tree::{self, Node};

const MOST: usize = 4;

struct Names {
    body: u32,
    consequent: u32,
    id: u32,
    if_statement: u32,
    block: u32,
    return_statement: u32,
}

fn name(text: &str) -> u32 {
    tree::name_of(text)
}

fn names() -> &'static Names {
    static NAMES: std::sync::OnceLock<Names> = std::sync::OnceLock::new();
    NAMES.get_or_init(|| Names {
        body: name("body"),
        consequent: name("consequent"),
        id: name("id"),
        if_statement: name("IfStatement"),
        block: name("BlockStatement"),
        return_statement: name("ReturnStatement"),
    })
}

fn returns(names: &Names, statement: Node) -> bool {
    let kind = tree::kind(statement);
    if kind == names.return_statement {
        return true;
    }
    kind == names.block && tree::field(statement, names.body).last().is_some_and(|last| tree::kind(*last) == names.return_statement)
}

fn guard(names: &Names, statement: Node) -> bool {
    tree::kind(statement) == names.if_statement && tree::child(statement, names.consequent).is_some_and(|then| returns(names, then))
}

struct Plugin;

impl Guest for Plugin {
    fn check(function: Node) -> Result<Vec<Report>, String> {
        let names = names();
        let Some(body) = tree::child(function, names.body) else { return Ok(Vec::new()) };
        let guards = tree::field(body, names.body).into_iter().filter(|statement| guard(&names, *statement)).count();
        if guards <= MOST {
            return Ok(Vec::new());
        }
        let named = tree::child(function, names.id).map(tree::text).unwrap_or_else(|| "this function".into());
        Ok(vec![Report { node: function, captures: vec![("NAME".into(), named), ("COUNT".into(), guards.to_string())] }])
    }
}

export!(Plugin);
