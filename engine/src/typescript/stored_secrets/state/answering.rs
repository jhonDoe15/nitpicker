//! How answers are written, what waits to run and what was found.
use crate::typescript::stored_secrets::value::{Closure, Row, Schema, Value};
use std::sync::Arc;

/// How the answers of the running entry are written.
#[derive(Clone, Default)]
pub struct Answering {
    /// `ClassSerializerInterceptor` runs, so `@Exclude()` counts.
    pub excluding: bool,
    /// The schema that the answer is written with.
    pub keep: Option<Schema>,
    /// Something that cannot be read changes the answer.
    pub silent: bool,
}

/// A handler that waits until every module has run.
pub struct Entry {
    pub closure: Arc<Closure>,
    pub arguments: Vec<Value>,
    pub answers: bool,
    pub answering: Answering,
}

/// What holds for every route of the project.
#[derive(Default)]
pub struct Facts {
    /// What the sign-in of the app puts on the request.
    pub user: Option<Value>,
    /// Passport loads the user from the session.
    pub deserialized: bool,
    /// Some code of the app puts its own user on the request.
    pub assigns_user: bool,
    pub unreadable_middleware: bool,
    pub excluding_all: bool,
    pub unreadable_interceptor: bool,
    /// The app rewrites every JSON answer of its server.
    pub replaced_json: bool,
    pub sessions: Vec<Value>,
}

pub struct Finding {
    pub module: usize,
    pub at: u32,
    pub columns: Vec<String>,
    pub origins: Vec<usize>,
    pub row: Row,
    pub token: bool,
    pub excluding: bool,
}

#[derive(Default)]
pub struct Found {
    pub all: Vec<Finding>,
}
