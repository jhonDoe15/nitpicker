//! One loaded project that several servers ask.
use super::{Project, Server};
use crate::typescript::types::channel::Channel;
use crate::typescript::types::held::Held;
use std::sync::Arc;

impl Server {
    /// The open project for further servers; `None` when another compiler than the linked one answers.
    pub fn hold(&mut self) -> Option<Arc<Held>> {
        if self.held.is_none() {
            let linked = self.channel.linked_compiler()?.clone();
            self.held = Some(Held::new(linked, self.snapshot));
        }
        self.held.clone()
    }

    /// A server that asks about a project another one loaded, with a checker of its own.
    pub fn joining(held: &Arc<Held>, project: &Project) -> Server {
        let mut server = Server::over(Channel::joining(held.linked.clone()));
        server.snapshot = held.snapshot;
        server.project = project.id;
        server.is_joined = true;
        server.held = Some(Arc::clone(held));
        server
    }
}

#[cfg(test)]
#[path = "shared_tests.rs"]
mod tests;
