//! `reportSites` of `unbounded-fan-out.mts`: one report for each distinct remote call and collection a group's sites
//! start, unless the collection has a fixed size.
use super::sites::Site;
use crate::typescript::rules::contracts::infrastructure::interpolate;
use crate::typescript::rules::fan_out::bounds::Bounds;
use crate::typescript::rules::fan_out::io::Io;
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::fan_out::specs::Kind;
use crate::typescript::rules::lookups::fixed::Fixed;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::Context;
use std::cell::OnceCell;
use std::collections::HashSet;

const MAX_TEXT: usize = 50;

/// `FanOutScope`: the client origins and limiters of the file, built when a site first needs them.
pub struct Scope<'s, 'a, 'v> {
    pub env: Env<'s, 'a, 'v>,
    program: Node<'v>,
    io: OnceCell<Io<'s, 'a, 'v>>,
    bounds: OnceCell<Bounds<'s, 'a, 'v>>,
}

impl<'s, 'a, 'v> Scope<'s, 'a, 'v> {
    pub fn new(env: Env<'s, 'a, 'v>, program: Node<'v>) -> Self {
        Scope { env, program, io: OnceCell::new(), bounds: OnceCell::new() }
    }

    pub fn bounds(&self) -> &Bounds<'s, 'a, 'v> {
        self.bounds.get_or_init(|| Bounds::of(self.env, self.program))
    }

    fn io(&self) -> &Io<'s, 'a, 'v> {
        self.io.get_or_init(|| Io::of(self.env, self.program))
    }
}

/// What a group reports: its message, the data its message takes besides the site's, and its sites.
pub struct Group<'v> {
    pub node: Node<'v>,
    pub message: &'static str,
    pub data: (&'static str, String),
    pub sites: Vec<Site<'v>>,
}

fn shown(text: &str) -> &str {
    if text.encode_utf16().count() <= MAX_TEXT { text } else { "the collection" }
}

/// `reportSites`, with the collection text taken by `text_of`.
pub fn report_sites<'v>(
    context: &mut Context,
    scope: &Scope<'_, '_, 'v>,
    group: &Group<'v>,
    text_of: impl Fn(Node<'v>) -> String,
    rule: &str,
) {
    let mut reported: HashSet<(String, String)> = HashSet::new();
    for site in &group.sites {
        let Some(found) = scope.io().remote_in(site.worker) else { continue };
        let text = text_of(site.collection);
        let key = (found.operation.clone(), text.clone());
        if reported.contains(&key) || (Fixed { env: &scope.env }).is_fixed(site.collection) {
            continue;
        }
        reported.insert(key);
        let verb = if found.kind == Kind::Message { "publishes through" } else { "calls" };
        let via = found.via.map(|via| format!(" (which {verb} `{via}`)")).unwrap_or_default();
        let target = if found.kind == Kind::Message { "broker" } else { "remote service" };
        let data = [
            (group.data.0, group.data.1.as_str()),
            ("operation", found.operation.as_str()),
            ("via", via.as_str()),
            ("collection", shown(&text)),
            ("target", target),
        ];
        context.report_range(rule, group.node.start(), Some(group.node.end()), interpolate(group.message, &data));
    }
}
