//! A place at the program a session has loaded.
use super::{Session, SessionCounts};
use crate::typescript::types::held::Held;
use crate::typescript::types::server::{Project, Server};
use std::sync::Arc;

/// What a further session needs to ask about a program that is loaded.
pub struct Seat {
    held: Arc<Held>,
    project: Project,
    version: String,
    directory: String,
    root: String,
    files: Vec<String>,
}

impl Seat {
    /// `None` when another compiler than the linked one answers: it has one checker for a program.
    pub fn beside(session: &mut Session) -> Option<Seat> {
        Some(Seat {
            held: session.server.hold()?,
            project: session.project.clone(),
            version: session.version.clone(),
            directory: session.directory.clone(),
            root: session.root.clone(),
            files: session.files.clone(),
        })
    }

    /// A session with nothing asked yet: its types and what it keeps are its own.
    pub fn taken(&self) -> Session {
        let server = Server::joining(&self.held, &self.project);
        let counts = SessionCounts {
            program_files: self.files.len(),
            ..SessionCounts::default()
        };
        Session {
            version: self.version.clone(),
            directory: self.directory.clone(),
            root: self.root.clone(),
            files: self.files.clone(),
            counts,
            ..Session::on(server, self.project.clone())
        }
    }
}
