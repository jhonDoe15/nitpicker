//! Letting go of the project a shared compiler holds after its last call, until the next call asks for one.
use super::Server;
use serde_json::json;
use std::sync::Arc;

impl Server {
    /// A server that holds the latest snapshot of a shared compiler, when it has a project open that no call uses.
    pub fn joined_if_idle(&self) -> Option<Server> {
        let channel = self.channel.another()?;
        let (snapshot, project, seen) = channel.shared()?.snapshots.join_idle()?;
        let mut server = Server::on(channel, Arc::clone(&self.read));
        server.snapshot = snapshot;
        server.opened = Some(project);
        server.seen = seen;
        Some(server)
    }

    /// Closes the project and replaces the snapshot that holds it with one that holds none, so the compiler frees its
    /// program and types. Another call that joined the snapshot meanwhile keeps it, and nothing is replaced.
    pub fn close_idle(&mut self) -> Result<(), String> {
        let Some(tsconfig) = self.opened.take() else {
            return Ok(());
        };
        self.references.forget();
        let changes = json!({ "closeProjects": [tsconfig] });
        let answer = self.ask("updateSnapshot", json!({ "snapshot": self.snapshot, "changes": changes }))?;
        let snapshot = answer["snapshot"].as_u64().ok_or("no snapshot")?;
        let from = std::mem::replace(&mut self.snapshot, snapshot);
        let Some(shared) = self.channel.shared() else {
            return Ok(());
        };
        let (released, adopted) = shared.snapshots.adopt_closed(snapshot, self.seen, from);
        if !adopted {
            self.snapshot = 0;
        }
        self.release(&released);
        Ok(())
    }
}
