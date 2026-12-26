//! `reportSites` of `unbounded-fan-out.mts`: one report for each distinct remote call and collection a group's sites
//! start, unless the collection has a fixed size.
use super::limited::Limited;
use super::sites::Site;
use crate::typescript::rules::Context;
use crate::typescript::rules::contracts::infrastructure::interpolate;
use crate::typescript::rules::fan_out::bounds::Bounds;
use crate::typescript::rules::fan_out::io::{Elsewhere, Invocation, Io};
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::fan_out::specs::Kind;
use crate::typescript::rules::support::fixes::Fixes;
use crate::typescript::rules::support::view::Node;
use std::cell::OnceCell;
use std::collections::HashSet;
use std::path::Path;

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
        Scope {
            env,
            program,
            io: OnceCell::new(),
            bounds: OnceCell::new(),
        }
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
    if text.encode_utf16().count() <= MAX_TEXT {
        text
    } else {
        "the collection"
    }
}

/// `projectCall`: what a call that the file does not explain does in another file.
pub type ProjectCalls<'c, 'v> = &'c mut dyn FnMut(&Invocation<'v>, usize) -> Elsewhere;

/// What a rule adds to the reports of its groups: its id, the text a collection is named by, and what it suggests.
pub struct Reporting<'r, 'a, 'v> {
    pub rule: &'static str,
    pub text_of: &'r dyn Fn(Node<'v>) -> String,
    pub fixes_of: &'r dyn Fn(&Context<'a, 'v>, &Group<'v>) -> Fixes,
}

/// `reportSites`, with the collection text taken by `text_of`. With `calls`, only what other files start is reported:
/// the rule has reported the rest without types.
pub fn report_sites<'a, 'v>(
    context: &mut Context<'a, 'v>,
    scope: &Scope<'_, '_, 'v>,
    group: &Group<'v>,
    reporting: &Reporting<'_, 'a, 'v>,
    mut calls: Option<ProjectCalls<'_, 'v>>,
) {
    let mut reported: HashSet<(String, String)> = HashSet::new();
    let limited = Limited {
        env: &scope.env,
        path: Path::new(context.file.path),
    };
    for site in &group.sites {
        let in_file = scope.io().remote_in(site.worker);
        if (in_file.is_none() && calls.is_none()) || limited.is_limited(site.collection, group.node) {
            continue;
        }
        let known = in_file.is_some() && calls.is_some();
        let found = in_file.or_else(|| {
            calls
                .as_mut()
                .and_then(|calls| scope.io().remote_through(site.worker, *calls))
        });
        let Some(found) = found else { continue };
        let text = (reporting.text_of)(site.collection);
        if !reported.insert((found.operation.clone(), text.clone())) || known {
            continue;
        }
        let verb = if found.kind == Kind::Message {
            "publishes through"
        } else {
            "calls"
        };
        let via = found.via.map_or_default(|via| format!(" (which {verb} `{via}`)"));
        let target = if found.kind == Kind::Message {
            "broker"
        } else {
            "remote service"
        };
        let data = [
            (group.data.0, group.data.1.as_str()),
            ("operation", found.operation.as_str()),
            ("via", via.as_str()),
            ("collection", shown(&text)),
            ("target", target),
        ];
        let fixes = (reporting.fixes_of)(context, group);
        context.report_fixing(
            reporting.rule,
            (group.node.start(), Some(group.node.end())),
            interpolate(group.message, &data),
            &fixes,
        );
    }
}
