use super::Judge;
use crate::rust::rules::failures::as_empty::calls::fate::{Fate, knows_duplicates};
use crate::rust::rules::failures::as_empty::calls::{Called, Relation};
use crate::rust::rules::failures::as_empty::facts::unique::parts;
use crate::rust::rules::failures::as_empty::walk::state::{Event, Ran};
use crate::wording::things::things;
use crate::wording::verbs::Act;
use crate::wording::{has_word, words};

const ONCE: &[&str] = &[
    "bucket",
    "collection",
    "index",
    "table",
    "queue",
    "branch",
    "pod",
    "namespace",
    "topic",
    "container",
    "network",
    "volume",
    "stream",
    "consumer",
    "database",
    "keyspace",
    "schema",
    "folder",
    "directory",
    "subscription",
    "deployment",
    "configmap",
    "partition",
];
const BUILT: &[&str] = &[
    "response",
    "error",
    "url",
    "client",
    "connection",
    "context",
    "instance",
    "element",
    "server",
    "page",
    "window",
    "listener",
    "handler",
    "app",
    "provider",
    "pool",
    "engine",
    "runtime",
];
const ONE_TIME: &[&str] = &[
    "session",
    "checkout",
    "code",
    "challenge",
    "nonce",
    "captcha",
    "fork",
    "visit",
    "multipart",
];
const PLACEHOLDER: &[&str] = &[
    "default",
    "empty",
    "initial",
    "fallback",
    "mock",
    "draft",
    "guest",
    "demo",
    "sample",
    "anonymous",
    "temporary",
    "temp",
    "tmp",
    "dummy",
    "stub",
    "placeholder",
];
const TEXTS: &[&str] = &[
    "message",
    "mail",
    "email",
    "notification",
    "reply",
    "text",
    "sms",
    "alert",
];
const SENDING: &[&str] = &["send", "post", "charge", "notify"];
const SHOWN: &[&str] = &[
    "object", "page", "view", "json", "body", "card", "url", "content", "item",
];
const KNOWN: &[&str] = &["existing", "already", "exists", "duplicate", "exist"];
const SENT: &[&str] = &["sent", "already", "delivered", "notified", "emailed"];
const LIMITS: &[&str] = &[
    "limit",
    "limits",
    "limited",
    "quota",
    "throttle",
    "throttled",
    "cooldown",
    "recent",
    "recently",
];
const LIMITED: &[&str] = &["too_many", "toomany", "rate limit", "rate_limit", "ratelimit", "429"];
const HARMLESS: &[&str] = &[
    "on conflict",
    "on_conflict",
    "do_nothing",
    "insert ignore",
    "insert or ignore",
    "insert or replace",
    "insert_or_ignore",
    "replace into",
    "on duplicate key",
    "where not exists",
    "if not exists",
    "merge into",
    "upsert",
    "if_not_exists",
    "or_create",
    "or_insert",
    "idempoten",
    "or_ignore",
    "or_merge",
    "or_update",
    "or_replace",
    "or_get",
    "if_absent",
    "if_missing",
];

pub fn is_harmless(text: &str) -> bool {
    let text = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase();
    HARMLESS.iter().any(|sign| text.contains(sign))
}

fn sends(called: &Called) -> bool {
    !called.is_query() && SENDING.contains(&called.first_word().as_str()) && called.name != "post"
}

fn listed<'a>(given: &'a str) -> Vec<&'a str> {
    let open = given.trim_start_matches("rusqlite::").trim_start_matches("params!");
    let inner = open
        .strip_prefix(['[', '(', '{'])
        .and_then(|rest| rest.strip_suffix([']', ')', '}']));
    let Some(inner) = inner else { return vec![given] };
    let plain = |part: &'a str| part.trim_start_matches(['&', '*']).trim_end_matches(".clone()");
    parts(inner)
        .into_iter()
        .map(plain)
        .filter(|part| !part.is_empty())
        .collect()
}

impl Judge<'_, '_> {
    fn says(&self, known: &[&str]) -> bool {
        has_word(&self.read.name, known) || self.names().iter().any(|name| has_word(name, known))
    }

    fn says_known(&self, called: &Called) -> bool {
        let names = self.names();
        let is_other = |name: &String| {
            let about = things(name);
            !about.is_empty() && called.thing.as_ref().is_some_and(|thing| !about.contains(thing))
        };
        has_word(&self.read.name, KNOWN) || names.iter().any(|name| has_word(name, KNOWN) && !is_other(name))
    }

    fn is_kept_once(&self, called: &Called) -> bool {
        let own = [&called.name, &called.on].into_iter().any(|text| {
            words(text).iter().any(|word| {
                let one = word.strip_suffix('s').unwrap_or(word);
                ONCE.contains(&word.as_str()) || ONCE.contains(&one)
            })
        });
        let table = [&called.table, &self.read.table]
            .into_iter()
            .flatten()
            .any(|table| has_word(table, ONCE));
        let on = called.on.to_ascii_lowercase();
        let is_object = ["object_store", "key_value", "kv", "api", "k8s"]
            .iter()
            .any(|name| on.ends_with(name));
        let is_bucket = ["key_value", "object_store"]
            .iter()
            .any(|name| called.name.contains(name));
        let is_cluster = called
            .given
            .iter()
            .any(|given| given.contains("PostParams") || given == "pp");
        !called.is_query() && (own || is_object || is_bucket || is_cluster) || table && !called.is_query()
    }

    fn is_new_thing(&self, ran: &Ran) -> bool {
        let called = &ran.called;
        let words = words(&called.name);
        let is_about = |known: &[&str]| called.thing.as_deref().is_some_and(|thing| known.contains(&thing));
        let is_built = words.last().is_some_and(|word| BUILT.contains(&word.as_str()))
            || words.iter().any(|word| PLACEHOLDER.contains(&word.as_str()))
            || is_about(ONE_TIME)
            || called.first_word() == "post" && is_about(SHOWN)
            || sends(called) && is_about(TEXTS) && !self.says(SENT);
        if is_built || self.is_kept_once(called) {
            return false;
        }
        match self.read.relation(called) {
            Relation::Same => true,
            Relation::Different => false,
            Relation::Unsaid => {
                ran.takes_place && !sends(called) || self.says_known(called) || self.read.is_same_store(called)
            }
        }
    }

    fn is_a_limit(&self, ran: &Ran) -> bool {
        let answer = ran
            .because
            .map_or("", |because| self.text(because))
            .to_ascii_lowercase();
        let sql = self.read.sql.as_deref().unwrap_or_default().to_ascii_lowercase();
        let is_recent = sql.contains("interval") && (sql.contains("now()") || sql.contains("current_timestamp"));
        is_recent || LIMITED.iter().any(|sign| answer.contains(sign)) || self.says(LIMITS)
    }

    fn is_the_same_in_both(&self, ran: &Ran) -> bool {
        let view = self.view;
        let Some(because) = ran.because else { return false };
        let own = &ran.called;
        let key = &self.read.given;
        self.calls.inside(because).into_iter().any(|(node, other)| {
            if view.below(node).contains(&own.call) || other.call == self.read.call {
                return false;
            }
            let is_change = matches!(other.act, Some(Act::Store | Act::Patch));
            let shares = || {
                other
                    .given
                    .iter()
                    .any(|given| own.given.contains(given) && !key.contains(given))
            };
            let is_same_call = !own.is_query() && other.name == own.name && other.on == own.on;
            let is_same_thing = is_change && other.relation(own) != Relation::Different && shares();
            other.changes_a_store() && (is_same_call || is_same_thing)
        })
    }

    fn is_expected(&self, ran: &Ran) -> bool {
        let called = &ran.called;
        let own = std::iter::successors(Some(called.call), |at| self.view.parent(*at));
        let own = own.take_while(|at| !matches!(self.view.kind(*at), "block" | "match_arm" | "let_condition"));
        let text = own.last().map_or("", |node| self.view.text(node));
        let is_after_let = called.sql.as_deref().is_some_and(is_harmless);
        let statement = called.is_query() && is_harmless(&self.statement(called.call));
        let is_keyed = self.read.is_primary_key_lookup(self.view)
            || self
                .read
                .given
                .iter()
                .any(|given| given == "id" && called.given.contains(given));
        let is_keyed = is_keyed || self.is_asked_by_id(called) || self.is_made_under_the_id_asked_for(called);
        let is_known = knows_duplicates(text) && !called.is_query() && text.contains("map_err");
        is_harmless(text) || is_harmless(&called.name) || is_after_let || statement || is_keyed || is_known
    }

    fn is_asked_by_id(&self, called: &Called) -> bool {
        let (Some(read), Some(made)) = (&self.read.sql, &called.sql) else {
            return false;
        };
        let bare = |sql: &str| sql.split_whitespace().collect::<String>().to_ascii_lowercase();
        let is_by_id = bare(read).contains("whereid=");
        let gives_id = bare(made)
            .split_once('(')
            .is_some_and(|(_, columns)| columns.starts_with("id,"));
        let made: Vec<&str> = called.given.iter().skip(1).flat_map(|given| listed(given)).collect();
        is_by_id
            && gives_id
            && self
                .read
                .given
                .iter()
                .flat_map(|given| listed(given))
                .any(|one| made.contains(&one))
    }

    fn statement(&self, call: u32) -> String {
        let links = crate::rust::rules::per_item::queries::behind_locals(self.view, call);
        links
            .into_iter()
            .map(|link| self.view.text(link))
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn is_read_again(&self, before: &[Event]) -> bool {
        before.iter().any(|event| match event {
            Event::Read(read) => {
                read.name == self.read.name && read.on == self.read.on || self.read.relation(read) == Relation::Same
            }
            _ => false,
        })
    }

    pub fn is_made_again(&self, before: &[Event], ran: &Ran) -> bool {
        let called = &ran.called;
        if ran.because.is_none() || ran.fate != Fate::Passed {
            return false;
        }
        if self.function_name().starts_with("ensure_") || self.function_name() == "ensure" {
            return false;
        }
        let is_quality = self.read.first_word() == "is" && !self.says(KNOWN) && !self.says(SENT);
        let is_new = match called.act {
            Some(Act::Make) => self.is_new_thing(ran),
            Some(Act::Store) => self.is_same(called) && self.gives_random(called.call),
            _ => false,
        };
        let is_accepted = sends(called) && self.outcome.is_logged;
        is_new
            && !is_quality
            && !is_accepted
            && !self.is_a_limit(ran)
            && !self.is_read_again(before)
            && !self.is_the_same_in_both(ran)
            && !self.is_expected(ran)
            && !self.is_answered_by_looking_again(called)
    }
}
