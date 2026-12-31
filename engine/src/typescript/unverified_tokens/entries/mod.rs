//! Where the code of a project is run from: every way in, with what runs before it.
mod frameworks;
mod nest;
mod nest_gates;
mod routers;
mod servers;

use crate::typescript::value_flow::{Function, Module, Project};
use oxc_ast::ast::{Class, Expression};
use std::rc::Rc;

/// What a function is given.
#[derive(Clone, Copy, PartialEq)]
pub enum Takes {
    /// `(req, res, next)`, and the like.
    Request,
    /// The arguments that the caller of a server action writes.
    Caller,
    /// A socket and the request that opened it.
    Connection,
    /// The parameters of a NestJS handler, by their decorators.
    Decorated,
}

#[derive(Clone, Copy)]
pub enum Runs<'a> {
    Value(&'a Expression<'a>),
    Function(Function<'a>),
    /// A method of a class, or for a guard or an interceptor the whole class.
    Method(&'a Class<'a>, Option<&'a str>),
}

#[derive(Clone, Copy)]
pub struct Step<'a> {
    pub module: usize,
    pub runs: Runs<'a>,
    pub takes: Takes,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Answer {
    /// What it returns is only sent or thrown away.
    Sent,
    /// What it returns says who the caller is.
    User,
}

#[derive(Clone)]
pub struct Chain<'a> {
    pub gates: Vec<Step<'a>>,
    pub main: Step<'a>,
    pub answer: Answer,
    /// A gate that cannot be read, named after signing in, stands before it.
    pub unreadable: bool,
}

impl<'a> Chain<'a> {
    pub fn of(main: Step<'a>) -> Chain<'a> {
        Chain {
            gates: Vec::new(),
            main,
            answer: Answer::Sent,
            unreadable: false,
        }
    }
}

/// Whether a name speaks of who the caller is.
pub fn names_signing_in(name: &str) -> bool {
    const WORDS: [&str; 14] = [
        "auth",
        "session",
        "user",
        "sign",
        "login",
        "verif",
        "protect",
        "guard",
        "secur",
        "requir",
        "jwt",
        "token",
        "valid",
        "permission",
    ];
    let lowered = name.to_lowercase();
    WORDS.iter().any(|word| lowered.contains(word))
}

pub type Sources<'a> = Vec<(usize, Rc<Module<'a>>, String)>;

pub fn chains<'a>(project: &mut Project<'a>, listed: &[(usize, &str)]) -> Vec<Chain<'a>> {
    let sources: Sources<'a> = listed
        .iter()
        .map(|(module, name)| (*module, project.modules[*module].clone(), name.to_string()))
        .collect();
    let mut found = servers::chains(project, &sources);
    found.extend(nest::chains(project, &sources));
    found.extend(frameworks::chains(&sources));
    found
}
