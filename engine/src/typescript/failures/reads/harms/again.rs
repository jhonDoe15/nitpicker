//! Something is made although there may be one already.
use super::Judge;
use crate::typescript::failures::calls::view::method;
use crate::typescript::failures::calls::{Act, Called, Relation};
use crate::typescript::failures::reads::follow::{Event, Site, What};
use crate::typescript::failures::signs::awaited::is_awaited;
use crate::typescript::support::words::words;
use oxc_ast::AstKind;
use oxc_ast::ast::{CallExpression, Expression};
use oxc_span::{GetSpan, Span};

/// Things that are built and not stored, that a name can stand for only once, or that hold other things.
const NOT_STORED: &[&str] = &[
    "response",
    "error",
    "url",
    "client",
    "schema",
    "bucket",
    "collection",
    "index",
    "table",
    "queue",
    "branch",
    "connection",
    "context",
    "instance",
    "element",
    "logger",
    "server",
    "stream",
    "page",
    "window",
    "database",
    "topic",
    "tab",
    "metadata",
    "folder",
    "directory",
    "listener",
    "handler",
    "app",
    "provider",
    "token",
    "session",
];
/// Things that hold for one visit, so a new one is made each time.
const ONE_TIME: &[&str] = &["session", "checkout", "code", "otp", "challenge", "nonce", "captcha"];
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
/// What goes out says anything, and not the thing that was looked for.
const TEXTS: &[&str] = &["message", "mail", "email", "notification", "reply", "text", "sms", "alert"];
const SENDING: &[&str] = &["send", "post", "charge"];
const SAYS_KNOWN: &[&str] = &["existing", "already", "exists", "duplicate", "exist"];
/// What the code says where it expects that the store refuses a duplicate, or does nothing about it.
const EXPECTED: &[&str] =
    &["P2002", "23505", "409", "11000", "onflict", "xists", "ALREADY", "ONFLICT", "XISTS", "uplicate"];
/// Ways to say that a second one is left out, in small letters.
const HARMLESS: &[&str] = &[
    "onconflict",
    "skipduplicate",
    "ignoreduplicate",
    "orignore(",
    "insertorignore",
    "onduplicate",
    "idempoten",
    "upsert",
    "ifnotexist",
    "ifmissing",
    "ifabsent",
    "ifneeded",
    "findorcreate",
    "getorcreate",
    "connectorcreate",
    "updateorcreate",
    "createorupdate",
    "on conflict",
    "insert ignore",
    "insert or ignore",
    "on duplicate key",
    "where not exists",
    "if not exists",
    "merge into",
    "overwrite: true",
];

/// Something goes out, unlike `api.post('/hooks')`, which makes a thing.
pub fn sends(called: &Called) -> bool {
    called.name != "post" && SENDING.contains(&called.first_word().as_str())
}

fn name_of<'b>(call: &'b CallExpression<'b>) -> &'b str {
    method(call).map_or("", |(_, name)| name)
}

fn is_harmless(text: &str) -> bool {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    HARMLESS.iter().any(|sign| text.contains(sign))
}

fn handles_duplicates(text: &str) -> bool {
    is_harmless(text) || EXPECTED.iter().any(|sign| text.contains(sign))
}

impl<'b> Judge<'_, 'b> {
    pub(super) fn is_made_again(
        &self,
        before: &[Event<'b>],
        call: &'b CallExpression<'b>,
        called: &Called,
        takes_place: bool,
    ) -> bool {
        let is_new = match called.act {
            Some(Act::Make) => self.is_new_thing(called, takes_place),
            Some(Act::Store | Act::Patch) => self.is_same(called) && self.gives_random(call),
            _ => false,
        };
        let is_read_again = || {
            let mut reads = before.iter().filter_map(|event| match &event.what {
                What::Read { called } => Some(called),
                _ => None,
            });
            reads.any(|read| read.relation(called) == Relation::Same)
        };
        let is_accepted = || sends(called) && self.entry.drop.logged;
        let is_expected = || {
            let made = self.with_spread(call, called);
            let is_keyed = self.reads().any(|read| read.is_keyed_like(&made));
            called.act == Some(Act::Make) && (is_keyed || self.is_expected(call))
        };
        is_new && !is_accepted() && !is_read_again() && !is_expected()
    }

    /// The call with what `{ ...base, name }` takes from `base`.
    fn with_spread(&self, call: &'b CallExpression<'b>, called: &Called) -> Called {
        let nodes = self.scope.nodes;
        let mut called = called.clone();
        for (_, kind) in nodes.within(call.span) {
            if let AstKind::SpreadElement(spread) = kind
                && let Expression::Identifier(name) = spread.argument.get_inner_expression()
                && let Some(base) = nodes.initializer(name)
            {
                called.also_given(base, |at| nodes.text(at).to_string());
            }
        }
        called
    }

    fn is_new_thing(&self, called: &Called, takes_place: bool) -> bool {
        let words = called.words();
        let is_built = words.last().is_some_and(|word| NOT_STORED.contains(&word.as_str()))
            || words.iter().any(|word| PLACEHOLDER.contains(&word.as_str()))
            || called.is_about(ONE_TIME)
            || (sends(called) && called.is_about(TEXTS));
        if is_built {
            return false;
        }
        match self.relation(called) {
            Relation::Same => true,
            Relation::Different => takes_place && !sends(called),
            Relation::Unsaid => (takes_place && !sends(called)) || self.says_known(),
        }
    }

    /// The failed read answers whether there is one already, by the name it is kept under.
    fn says_known(&self) -> bool {
        let nodes = self.scope.nodes;
        let says = |name: &str| words(name).iter().any(|word| SAYS_KNOWN.contains(&word.as_str()));
        let region = match &self.entry.site {
            Site::Call(span, _) | Site::Clause { tried: span, .. } => *span,
        };
        let names = nodes.semantic.nodes().iter().filter_map(|node| match node.kind() {
            AstKind::VariableDeclarator(variable) => {
                let is_there = variable.span.contains_inclusive(region) || region.contains_inclusive(variable.span);
                let is_near = nodes.function(node.id()) == Some(self.entry.function);
                variable.id.get_identifier_name().filter(|_| is_there && is_near)
            }
            _ => None,
        });
        names.into_iter().any(|name| says(&name)) || says(&self.entry.drop.read.name)
    }

    /// The code that runs when the thing cannot be made looks for it once more.
    fn looks_again(&self, region: Span) -> bool {
        let nodes = self.scope.nodes;
        nodes.within(region).any(|(_, kind)| match kind {
            AstKind::CallExpression(call) => {
                let called = Called::of(call, nodes.text(call.span));
                let is_same = self.reads().any(|read| read.shown == called.shown);
                let is_read = called.act == Some(Act::Read) && is_awaited(nodes, call);
                is_same || (is_read && self.relation(&called) == Relation::Same)
            }
            _ => false,
        })
    }

    /// The store refuses a second one, and the code knows.
    fn is_expected(&self, call: &'b CallExpression<'b>) -> bool {
        let nodes = self.scope.nodes;
        let own = nodes.text(nodes.semantic.nodes().kind(self.entry.function).span());
        // CouchDB refuses a document without the revision that is stored.
        if own.contains("_rev:") || is_harmless(nodes.text(call.span)) || self.target_says(call, handles_duplicates) {
            return true;
        }
        let above = nodes.semantic.nodes().ancestors(call.node_id.get()).map(|above| above.kind());
        let mut inside = above.take_while(|kind| !matches!(kind, AstKind::Function(_)));
        inside.any(|kind| match kind {
            AstKind::TryStatement(tried) if tried.block.span.contains_inclusive(call.span) => tried
                .handler
                .as_ref()
                .is_some_and(|handler| handles_duplicates(nodes.text(handler.span)) || self.looks_again(handler.span)),
            AstKind::CallExpression(around)
                if method(around).is_some_and(|(_, name)| name == "catch" || name == "then") =>
            {
                let given = around.arguments.iter().any(|given| {
                    let is_handler = given.as_expression().is_some_and(|given| given.is_function());
                    handles_duplicates(nodes.text(given.span()))
                        || (name_of(around) == "catch" && is_handler && self.looks_again(given.span()))
                });
                given && around.callee.span().contains_inclusive(call.span)
            }
            AstKind::CallExpression(around) => is_harmless(nodes.text(around.callee.span())),
            _ => false,
        })
    }
}
