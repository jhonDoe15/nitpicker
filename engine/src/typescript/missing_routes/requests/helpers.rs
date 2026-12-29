use super::{Client, Reader, client_of};
use crate::typescript::missing_routes::code::{Call, Expr, Module, Prop};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

#[derive(Default)]
pub struct Helpers {
    known: HashMap<(PathBuf, usize), Option<usize>>,
}

pub fn uses(module: &Module, value: &Expr, function: usize, depth: usize) -> bool {
    let next = |inner: &Expr| depth < 8 && uses(module, inner, function, depth + 1);
    match value {
        Expr::Param(of, _) | Expr::Rest(of, _) => *of == function,
        Expr::Var(index) => next(&module.bindings[*index].value),
        Expr::Join(parts) | Expr::Array(parts) => parts.iter().any(next),
        Expr::Member(inner, _) | Expr::Spread(inner) => next(inner),
        Expr::Call(callee, args) | Expr::New(callee, args) => next(callee) || args.iter().any(next),
        Expr::Choice(choice) => next(&choice.tested) || next(&choice.then) || next(&choice.otherwise),
        Expr::Either(first, second) => next(first) || next(second),
        Expr::Object(props) => props.iter().any(|prop| match prop {
            Prop::Pair(_, value) | Prop::Spread(value) => next(value),
            Prop::Computed => false,
        }),
        _ => false,
    }
}

fn sends(client: &Client) -> bool {
    matches!(
        client,
        Client::Fetch | Client::Beacon | Client::Events | Client::Axios { .. }
    )
}

impl Helpers {
    pub fn inner<'m>(&mut self, reader: &Reader, module: &'m Rc<Module>, function: usize) -> Option<&'m Call> {
        let found = *self.known.entry((module.path.clone(), function)).or_insert_with(|| {
            let mut calls = module.calls.iter().enumerate().filter(|(_, call)| {
                call.within.contains(&function)
                    && call.args.iter().any(|argument| uses(module, argument, function, 0))
                    && sends(&client_of(reader.modules, module, call, None))
            });
            let first = calls.next().map(|(at, _)| at);
            first.filter(|_| calls.next().is_none())
        });
        found.map(|at| &module.calls[at])
    }
}
