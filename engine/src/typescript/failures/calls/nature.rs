//! What kind of thing a call works on: a stored one, a copy, a file, or something the program holds itself.
use super::given::{Given, Lookup, has_same_key};
use super::things::things;
use super::{Act, Called, has_word};
use crate::typescript::support::words::words;

const KEEPS_COPIES: &[&str] = &["cache", "redis", "memo", "memoize", "memcached"];
const IN_BROWSER: &[&str] = &["localStorage", "sessionStorage", "AsyncStorage", "SecureStore", "indexedDB"];
const IN_ANSWERS: &[&str] =
    &["res", "response", "reply", "Response", "headers", "params", "searchParams", "formData", "cookies"];
/// First words of calls that ask for one thing by its key.
const ASKING_BY_KEY: &[&str] = &["get", "retrieve", "describe", "read", "fetch", "inspect", "head"];
/// Objects of the language, whose methods are named like reads and changes.
const LANGUAGE: &[&str] = &["Promise", "Object", "Array", "Reflect", "Map", "Set", "JSON", "Math"];
/// Verbs for a thing that the program itself runs, such as a worker or a browser.
const CLOSING: &[&str] = &["close", "stop", "terminate", "kill", "destroy", "complete", "finish"];
/// Those that are said of nothing that is stored.
const ENDING: &[&str] = &["stop", "terminate", "kill"];
/// Things that the program itself holds, unlike the account of `closeAccount(account)`.
const HANDLES: &[&str] = &[
    "agent",
    "browser",
    "bot",
    "channel",
    "client",
    "conn",
    "connection",
    "connections",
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
    "workers",
    "writer",
    "ws",
];
/// Things that are kept under a name by a service, and by a database only where it is told to.
const DATABASES: &[&str] = &[
    "db",
    "database",
    "prisma",
    "knex",
    "drizzle",
    "supabase",
    "repo",
    "repository",
    "dao",
    "dal",
    "model",
    "models",
    "store",
    "service",
    "manager",
    "tx",
    "trx",
    "orm",
    "this",
];
const SINGLE_KEYS: &[&str] = &["name", "slug", "tag", "ref"];
/// Words for a removal that finds the items by itself.
const WHOLE: &[&str] = &["all", "many", "by", "every", "where", "rest", "remaining", "other", "others", "for", "of"];

impl Called {
    /// Asks what a thing is like and not whether there is one: `isBlacklistedEmail`.
    pub fn is_about_quality(&self) -> bool {
        let is_sent = has_word(&self.name, &["sent", "delivered", "notified"]);
        self.first_word() == "is" && things(&self.name).len() > 1 && !is_sent
    }

    /// Makes the thing under the id that this call looked it up by.
    pub fn is_keyed_like(&self, made: &Called) -> bool {
        let first = self.first_word();
        let lookup = match () {
            () if ASKING_BY_KEY.contains(&self.name.as_str()) || first == "describe" => Lookup::ByKey,
            () if ASKING_BY_KEY.contains(&first.as_str()) => Lookup::ByMember,
            () => Lookup::Other,
        };
        let is_given_whole = || {
            let own = |read: &Given, made: &Given| {
                let is_part = read.text.strip_prefix(&made.text).is_some_and(|rest| [".id", ".name"].contains(&rest));
                let place = self.store.rsplit('.').next().unwrap_or_default().to_ascii_lowercase();
                let is_named_so = place.starts_with(&made.text.to_ascii_lowercase());
                let is_thing = self.thing.is_some() && things(&made.text).pop() == self.thing;
                is_part && (is_named_so || is_thing)
            };
            self.given.iter().any(|read| made.given.iter().any(|made| made.name.is_none() && own(read, made)))
        };
        // Adding what is there already to a set changes nothing: `member.roles.add(role)`.
        let is_added = || {
            let is_same = |made: &Given| made.name.is_none() && self.given.iter().any(|read| read.text == made.text);
            made.name == "add" && made.given.first().is_some_and(is_same)
        };
        // `docker.getContainer('db')`: one argument is the key, where the service keeps things under a name.
        let is_named = || {
            let [Given { name: None, text, .. }] = self.given.as_slice() else { return false };
            let is_same = |made: &Given| {
                made.name.as_deref().is_some_and(|name| SINGLE_KEYS.contains(&name)) && made.text == *text
            };
            let is_service = self.holder().is_some() && !has_word(&self.store, DATABASES);
            is_service && self.store == made.store && made.given.iter().any(is_same)
        };
        (self.is_of_cluster() && made.is_of_cluster())
            || is_named()
            || has_same_key(&self.given, lookup, &made.given, &made.words())
            || is_given_whole()
            || is_added()
    }

    /// Kubernetes keeps everything under a name and refuses a second one.
    fn is_of_cluster(&self) -> bool {
        has_word(&self.shown, &["namespaced", "k8s", "kube", "kubernetes"]) || self.shown.contains("V1Api")
    }

    pub fn is_about(&self, known: &[&str]) -> bool {
        self.thing.as_deref().is_some_and(|thing| known.contains(&thing))
    }

    /// Works on files through an object: `this.fileService.exists`.
    pub fn is_of_files(&self) -> bool {
        let holder = words(self.store.rsplit('.').next().unwrap_or_default());
        let has = |known: &[&str]| holder.iter().any(|word| known.contains(&word.as_str()));
        has(&["fs", "filesystem"])
            || (has(&["file", "files"])
                && has(&["service", "system", "manager", "util", "utils", "host", "provider", "helper"]))
    }

    /// How many values the call is given.
    pub fn is_given_nothing(&self) -> bool {
        self.given.is_empty()
    }

    /// The call is given the key of something and not the thing itself.
    pub fn is_given_key(&self) -> bool {
        let is_key = |text: &str| {
            words(text.rsplit('.').next().unwrap_or_default())
                .pop()
                .is_some_and(|word| ["id", "key", "name", "slug", "uuid"].contains(&word.as_str()))
        };
        self.given.iter().any(|given| is_key(&given.text) || given.name.as_deref().is_some_and(is_key))
    }

    /// Keeps copies of what is stored elsewhere.
    pub fn is_cache(&self) -> bool {
        has_word(&self.shown, KEEPS_COPIES) || self.shown.split('.').any(|name| name.eq_ignore_ascii_case("kv"))
    }

    pub fn is_in_browser(&self) -> bool {
        let is_item = ["getItem", "setItem", "removeItem"].contains(&self.name.as_str());
        let store = self.store.to_ascii_lowercase();
        (is_item && store.ends_with("storage"))
            || self.shown.split('.').any(|name| IN_BROWSER.contains(&name))
            || self.shown.starts_with("chrome.storage")
    }

    /// Changes something that outlives the program, as far as its names say.
    pub fn is_stored_change(&self) -> bool {
        let root = self.root();
        self.act.is_some_and(Act::is_change)
            && !self.is_cache()
            && !self.is_in_browser()
            && !IN_ANSWERS.contains(&root)
            && !IN_ANSWERS.contains(&self.store.rsplit('.').next().unwrap_or_default())
    }

    pub fn is_of_language(&self) -> bool {
        LANGUAGE.contains(&self.root())
    }

    /// Gives back what the program itself holds: `closePool(pool)`, `worker.stop()`.
    pub fn closes_down(&self) -> bool {
        let verb = self.first_word();
        let is_handle = has_word(&self.shown, HANDLES) || self.given.iter().any(|given| has_word(&given.text, HANDLES));
        let is_running = self.given.is_empty() && ENDING.contains(&verb.as_str());
        let is_own = self.holder().is_none() && self.words().len() == 1 && self.given.is_empty();
        CLOSING.contains(&verb.as_str()) && (is_handle || is_running || is_own) && !self.is_given_key()
    }

    /// Takes one thing by its id or by itself: `revokeSession(currentId)`, unlike `revokeSessions(userId)`.
    pub fn takes_one(&self) -> bool {
        let words = self.words();
        let is_key = |given: &Given| given.name.as_deref().is_some_and(|name| ["id", "_id"].contains(&name));
        let is_plural = words.last().is_some_and(|word| word.ends_with('s') && !word.ends_with("ss"));
        let is_plain = self.given.iter().all(|given| given.name.is_none());
        !self.given.is_empty()
            && !words.iter().any(|word| WHOLE.contains(&word.as_str()))
            && (self.given.iter().all(is_key) || (is_plain && words.len() > 1 && !is_plural))
    }
}
