//! Which calls give back something that the program itself holds, such as a connection.
use crate::typescript::failures::calls::Called;
use crate::typescript::support::words::words;

/// Verbs for a thing that the program itself runs, such as a worker or a browser.
const CLOSING: &[&str] = &["close", "stop", "terminate", "kill", "destroy", "complete", "finish"];
/// Those that are said of nothing that is stored.
const ENDING: &[&str] = &["stop", "terminate", "kill"];
/// Things that the program itself holds, unlike the account of `closeAccount(account)`.
const HANDLES: &[&str] = &[
    "agent",
    "bot",
    "browser",
    "channel",
    "client",
    "conn",
    "connection",
    "consumer",
    "context",
    "cursor",
    "database",
    "db",
    "driver",
    "handle",
    "interval",
    "listener",
    "loader",
    "logger",
    "modal",
    "observer",
    "page",
    "pool",
    "process",
    "producer",
    "progress",
    "proxy",
    "reader",
    "recorder",
    "redis",
    "resource",
    "scheduler",
    "sdk",
    "server",
    "socket",
    "span",
    "spinner",
    "stream",
    "tab",
    "terminal",
    "timer",
    "trace",
    "tracer",
    "transport",
    "tunnel",
    "watcher",
    "window",
    "worker",
    "writer",
    "ws",
];
/// Words behind the name of a thing that say how it is held or closed: `browserRef.current`, `closeServerSafely`.
const HOLDING: &[&str] = &[
    "ref", "current", "instance", "object", "thread", "promise", "all", "every", "down", "now", "safe", "quiet",
];
/// Words after which a name says how, not what: `closeWithTimeout`.
const HOW: &[&str] = &[
    "with", "if", "on", "after", "before", "when", "and", "or", "in", "by", "for", "from", "of",
];

/// The last word that says what a name stands for.
fn head(words: impl DoubleEndedIterator<Item = String>) -> Option<String> {
    let named = words.map(|word| word.trim_end_matches(char::is_numeric).to_string());
    named
        .rev()
        .find(|word| !word.is_empty() && !word.ends_with("ly") && !HOLDING.contains(&word.as_str()))
}

fn is_handle(word: &str) -> bool {
    HANDLES.contains(&word) || word.strip_suffix('s').is_some_and(|one| HANDLES.contains(&one))
}

impl Called {
    /// What is closed: `pool` of `closePool(x)`, else `tickets` of `client.tickets.close(x)`, else `server` of
    /// `close(server)`.
    fn closed(&self) -> Option<String> {
        let named = self
            .words()
            .into_iter()
            .skip(1)
            .take_while(|word| !HOW.contains(&word.as_str()));
        let named = head(named.collect::<Vec<_>>().into_iter());
        let store = || head(words(&self.store).into_iter()).filter(|word| word != "this");
        named
            .or_else(store)
            .or_else(|| head(words(&self.given.first()?.text).into_iter()))
    }

    /// Gives back what the program itself holds: `closePool(pool)`, `worker.stop()`.
    pub fn closes_down(&self) -> bool {
        let verb = self.first_word();
        let is_running = self.given.is_empty() && ENDING.contains(&verb.as_str());
        let is_own = self.holder().is_none() && self.words().len() == 1 && self.given.is_empty();
        let is_held = || self.closed().is_some_and(|word| is_handle(&word));
        CLOSING.contains(&verb.as_str()) && !self.is_given_key() && (is_running || is_own || is_held())
    }
}
