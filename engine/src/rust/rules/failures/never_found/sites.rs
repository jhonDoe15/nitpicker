use super::judged::{arms, judges, names_it, owner, path_of};
use super::{Handed, ID, MESSAGE, Name};
use crate::engine::finding::Finding;
use crate::rust::rules::support::{View, arguments, bound, callee, in_test, receiver};

const QUERIES: &[&str] = &["sqlx::query", "sqlx::raw_sql", "sqlx::QueryBuilder"];
const KEEPS_THE_ERROR: &[&str] = &["map", "inspect", "inspect_err"];
const MOST_LETS: usize = 3;

#[derive(Default)]
pub struct Sites {
    pub dead: Vec<Finding>,
    pub handed: Vec<Handed>,
}

struct Site<'a, 'f> {
    view: &'a View<'f>,
    at: Finding,
    is_dead: bool,
    handed: Vec<Handed>,
}

fn chain_root(view: &View, node: u32) -> u32 {
    let mut at = node;
    while let Some(inner) = receiver(view, at) {
        at = inner;
    }
    at
}

fn is_query(view: &View, node: u32, lets: usize) -> bool {
    let root = chain_root(view, node);
    let named = match view.kind(root) {
        "call_expression" => view
            .field(root, "function")
            .map(|function| path_of(view, function, view.text(function))),
        "macro_invocation" => view
            .field(root, "macro")
            .map(|called| path_of(view, root, view.text(called))),
        "identifier" => {
            return lets > 0 && bound_value(view, root).is_some_and(|value| is_query(view, value, lets - 1));
        }
        "reference_expression" => {
            return view
                .field(root, "value")
                .is_some_and(|value| is_query(view, value, lets));
        }
        _ => None,
    };
    named.is_some_and(|path| QUERIES.iter().any(|query| path.starts_with(query)))
}

fn bound_value(view: &View, name: u32) -> Option<u32> {
    let holder = view.bindings().resolve(name)?.holder;
    (view.kind(holder) == "let_declaration")
        .then(|| view.field(holder, "value"))
        .flatten()
}

fn is_execute(view: &View, call: u32) -> bool {
    callee(view, call) == Some("execute") && receiver(view, call).is_some() && is_query(view, call, MOST_LETS)
}

fn named<'a>(view: &View, node: u32, written: &'a str) -> (Option<String>, &'a str) {
    let (qualifier, name) = written.rsplit_once("::").unwrap_or(("", written));
    let last = qualifier.rsplit("::").next().unwrap_or(qualifier);
    let of = match last {
        "Self" => owner(view, node),
        _ => last.starts_with(char::is_uppercase).then(|| last.to_string()),
    };
    (of, name)
}

impl Site<'_, '_> {
    fn hand(&mut self, call: u32, error: &str) {
        let view = self.view;
        let Some(function) = view.field(call, "function") else {
            return;
        };
        let given = arguments(view, call);
        if given.len() < 2 {
            return;
        }
        let Some(position) = given
            .iter()
            .position(|one| view.text(*one).trim_start_matches(['&', '*']) == error)
        else {
            return;
        };
        let written = view.text(function);
        let (of, name) = match view.kind(function) {
            "identifier" | "scoped_identifier" => named(view, call, written),
            "field_expression" if receiver(view, call).is_some_and(|value| view.text(value) == "self") => {
                (owner(view, call), written.rsplit('.').next().unwrap_or(written))
            }
            _ => return,
        };
        let name = Name {
            owner: of,
            name: name.to_string(),
            count: given.len(),
        };
        self.handed.push(Handed {
            to: name,
            position,
            at: self.at.clone(),
        });
    }

    fn follow(&mut self, body: u32, error: &str) {
        if judges(self.view, body, error) {
            self.is_dead = true;
            return;
        }
        let calls: Vec<u32> = self
            .view
            .below(body)
            .filter(|node| self.view.kind(*node) == "call_expression")
            .collect();
        for call in calls {
            self.hand(call, error);
        }
    }

    fn mapped(&mut self, argument: u32) {
        let view = self.view;
        if view.kind(argument) != "closure_expression" {
            return;
        }
        let parameters = view.field(argument, "parameters");
        let names = parameters.map_or_default(|parameters| bound(view, parameters));
        if let (Some(body), Some(error)) = (view.field(argument, "body"), names.first()) {
            self.follow(body, error);
        }
    }

    fn matched(&mut self, pattern: u32, body: u32) {
        let written = self.view.text(pattern);
        if names_it(self.view, pattern) {
            self.is_dead |= !written.contains("Ok(");
        } else if written.starts_with("Err(") {
            for error in bound(self.view, pattern) {
                self.follow(body, &error);
            }
        }
    }

    fn consume(&mut self, value: u32, lets: usize) {
        let view = self.view;
        let Some(holder) = view.parent(value) else { return };
        let is_the_value = view.field(holder, "value") == Some(value);
        match view.kind(holder) {
            "parenthesized_expression" => self.consume(holder, lets),
            "field_expression" if is_the_value => {
                let method = view.field(holder, "field").map_or("", |field| view.text(field));
                let Some(call) = view
                    .parent(holder)
                    .filter(|call| view.field(*call, "function") == Some(holder))
                else {
                    return;
                };
                if KEEPS_THE_ERROR.contains(&method) {
                    self.consume(call, lets);
                } else if let ("map_err" | "or_else", [argument]) = (method, arguments(view, call).as_slice()) {
                    self.mapped(*argument);
                }
            }
            "match_expression" if is_the_value => {
                for (pattern, body) in arms(view, holder) {
                    self.matched(pattern, body);
                }
            }
            "let_condition" if is_the_value => {
                let found = view.field(holder, "pattern");
                let body = view.parent(holder).and_then(|branch| view.field(branch, "consequence"));
                if let (Some(pattern), Some(body)) = (found, body) {
                    self.matched(pattern, body);
                }
            }
            "let_declaration" if is_the_value && lets > 0 && !view.text(holder).starts_with("let mut ") => {
                let Some(pattern) = view.field(holder, "pattern") else {
                    return;
                };
                let bindings = view.bindings();
                let uses: Vec<u32> = view
                    .all()
                    .filter(|node| bindings.resolve(*node).is_some_and(|binding| binding.node == pattern))
                    .collect();
                for one in uses {
                    self.consume(one, lets - 1);
                }
            }
            _ => {}
        }
    }
}

fn counts_the_rows(view: &View, call: u32) -> bool {
    let body = view.bindings().body(call).map(|body| body.node);
    body.is_some_and(|body| view.text(body).contains("rows_affected"))
}

pub fn found(view: &View) -> Sites {
    let mut sites = Sites::default();
    for call in view.all().filter(|node| view.kind(*node) == "call_expression") {
        if !is_execute(view, call) || in_test(view, call) || counts_the_rows(view, call) {
            continue;
        }
        let Some(awaited) = view
            .parent(call)
            .filter(|parent| view.kind(*parent) == "await_expression")
        else {
            continue;
        };
        let Some(method) = view
            .field(call, "function")
            .and_then(|function| view.field(function, "field"))
        else {
            continue;
        };
        let (line, column) = view.place(&view.file.text, view.nodes[method as usize].start);
        let mut at = Finding::of_file(&view.file.path, ID.to_string(), MESSAGE.to_string());
        (at.line, at.column) = (line, column);
        let mut site = Site {
            view,
            at,
            is_dead: false,
            handed: Vec::new(),
        };
        site.consume(awaited, MOST_LETS);
        if site.is_dead {
            sites.dead.push(site.at);
        } else {
            sites.handed.extend(site.handed);
        }
    }
    sites
}
