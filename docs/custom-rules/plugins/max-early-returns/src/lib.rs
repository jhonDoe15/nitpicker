//! A function may return early at most `MOST` times: every `return` before the last statement of its body counts,
//! wherever it is nested, except inside nested functions, which are checked on their own.
wit_bindgen::generate!({ path: "wit", world: "plugin" });

use exports::nitpicker::rule::rule::{Guest, Report};
use nitpicker::rule::tree::{self, Name, Node};

const MOST: usize = 3;

/// Kind and field names as numbers, looked up once per instance.
struct Names {
    functions: [Name; 3],
    return_statement: Name,
    body: Name,
    id: Name,
}

fn names() -> &'static Names {
    static NAMES: std::sync::OnceLock<Names> = std::sync::OnceLock::new();
    NAMES.get_or_init(|| Names {
        functions: ["FunctionDeclaration", "FunctionExpression", "ArrowFunctionExpression"].map(tree::name_of),
        return_statement: tree::name_of("ReturnStatement"),
        body: tree::name_of("body"),
        id: tree::name_of("id"),
    })
}

/// The `return` statements under `node`, leaving out nested functions.
fn returns(names: &Names, node: Node, found: &mut Vec<Node>) {
    for child in tree::children(node) {
        let kind = tree::kind(child);
        if kind == names.return_statement {
            found.push(child);
        }
        if !names.functions.contains(&kind) {
            returns(names, child, found);
        }
    }
}

struct Plugin;

impl Guest for Plugin {
    fn check(function: Node) -> Result<Vec<Report>, String> {
        let names = names();
        let Some(body) = tree::child(function, names.body) else { return Ok(Vec::new()) };
        let mut found = Vec::new();
        returns(names, body, &mut found);
        let last = tree::field(body, names.body).last().copied();
        let early = found.iter().filter(|statement| Some(**statement) != last).count();
        if early <= MOST {
            return Ok(Vec::new());
        }
        let name = tree::child(function, names.id).map_or_else(|| "this function".to_string(), tree::text);
        Ok(vec![Report { node: function, captures: vec![("NAME".into(), name), ("COUNT".into(), early.to_string())] }])
    }
}

export!(Plugin);
