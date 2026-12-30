//! The program that the sessions of one call share.
use super::super::types::Types;
use crate::typescript::types::compiler;
use crate::typescript::types::session::seat::Seat;
use std::path::Path;
use std::sync::OnceLock;

/// The project the sessions of a call ask about.
pub struct Program<'p> {
    compiler: &'p Path,
    project: &'p str,
    /// Whether one program answers all of them. A compiler behind a pipe has a single checker, so there each session
    /// starts its own.
    is_shared: bool,
    seat: OnceLock<Result<Seat, String>>,
}

impl<'p> Program<'p> {
    pub fn of(compiler: &'p Path, project: &'p str, sessions: usize) -> Program<'p> {
        let is_linked = || compiler::supported(compiler).is_ok_and(|found| found.is_linked);
        Program {
            compiler,
            project,
            is_shared: sessions > 1 && is_linked(),
            seat: OnceLock::new(),
        }
    }

    /// A session with a program that no other one asks.
    pub fn load(&self) -> Result<Types, String> {
        Types::open(self.compiler, self.project)
    }

    /// The first session loads the program while the others wait, and they join it then.
    pub fn session(&self) -> Result<Types, String> {
        if !self.is_shared {
            return self.load();
        }
        let mut first = None;
        let seat = self.seat.get_or_init(|| {
            let mut types = self.load()?;
            let seat = Seat::beside(&mut types.session);
            first = Some(types);
            seat.ok_or_else(|| "the program takes no further sessions".to_string())
        });
        match (first, seat) {
            (Some(types), _) => Ok(types),
            (None, Ok(seat)) => Ok(Types::on(seat.taken())),
            (None, Err(reason)) => Err(reason.clone()),
        }
    }
}
