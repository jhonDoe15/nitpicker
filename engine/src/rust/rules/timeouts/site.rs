use crate::behaviours::{Answer, for_crate_of};
use crate::rust::crates::manifest::{self, Dependency};
use crate::rust::is_test;
use crate::rust::rules::crates::{model_of, resolved};
use crate::rust::rules::support::{View, attributes, callee, in_test};
use std::collections::HashSet;
use std::path::Path;

const WAITS_FOREVER: &str = "reqwest/async-client-without-timeout";

const DEFAULTS: &[&str] = &[
    "reqwest::Client::new",
    "reqwest::Client::default",
    "ureq::agent",
    "ureq::Agent::new",
    "ureq::Agent::new_with_defaults",
];

const BUILDERS: &[&str] = &[
    "reqwest::Client::builder",
    "reqwest::ClientBuilder::new",
    "reqwest::ClientBuilder::default",
    "ureq::builder",
    "ureq::AgentBuilder::new",
    "ureq::Agent::config_builder",
    "ureq::config::Config::builder",
];

const REQUESTS: &[&str] = &[
    "ureq::get",
    "ureq::post",
    "ureq::put",
    "ureq::delete",
    "ureq::head",
    "ureq::patch",
    "ureq::options",
    "ureq::trace",
    "ureq::connect",
    "ureq::request",
    "ureq::request_url",
];

const ENDPOINTS: &[&str] = &["new", "from_shared", "from_static", "builder"];
const TRANSPORT: &[&str] = &["Endpoint", "Channel"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Client,
    Builder,
    Get,
    Request,
    Endpoint,
}

impl Kind {
    pub fn makes_client(self) -> bool {
        matches!(self, Kind::Client | Kind::Builder)
    }
}

const NAMES: &[&str] = &[
    "agent",
    "builder",
    "config_builder",
    "connect",
    "default",
    "delete",
    "from_shared",
    "from_static",
    "get",
    "head",
    "new",
    "new_with_defaults",
    "options",
    "patch",
    "post",
    "put",
    "request",
    "request_url",
    "run",
    "trace",
];

const LIBRARIES: &[&str] = &["reqwest", "ureq", "tonic"];

pub fn mentions(text: &str) -> bool {
    LIBRARIES.iter().any(|name| text.contains(name))
}

pub fn may_run_a_request(path: &str) -> bool {
    let package = manifest::of(Path::new(path));
    let near = |one: &Dependency| one.path.is_some() || LIBRARIES.contains(&one.package.as_str());
    package.is_none_or(|package| package.dependencies.values().any(near))
}

pub struct Sites<'v, 'f> {
    view: &'v View<'f>,
    names: HashSet<&'v str>,
}

impl<'v, 'f> Sites<'v, 'f> {
    pub fn of(view: &'v View<'f>) -> Self {
        let renamed = view.all().filter(|node| view.kind(*node) == "use_as_clause");
        let aliases = renamed.filter_map(|node| Some(view.text(view.field(node, "alias")?)));
        Self {
            view,
            names: NAMES.iter().copied().chain(aliases).collect(),
        }
    }

    pub fn site(&self, call: u32) -> Option<(Kind, String)> {
        let view = self.view;
        let written = view
            .field(call, "function")
            .filter(|function| view.kind(*function) != "field_expression")?;
        if !self.names.contains(view.text(written).rsplit("::").next()?.trim()) {
            return None;
        }
        let path = resolved(view, call)?;
        let root = path.split("::").next()?;
        if root != "std" && model_of(view.file).dependency(root).is_none() {
            return None;
        }
        let kind = kind(&path)?;
        let stops = root == "reqwest" && for_crate_of(WAITS_FOREVER, Path::new(&view.file.path)) == Answer::Differs;
        (!stops).then_some((kind, path))
    }
}

fn kind(path: &str) -> Option<Kind> {
    if DEFAULTS.contains(&path) {
        return Some(Kind::Client);
    }
    if BUILDERS.contains(&path) {
        return Some(Kind::Builder);
    }
    if path == "reqwest::get" || path == "ureq::run" {
        return Some(Kind::Get);
    }
    if REQUESTS.contains(&path) {
        return Some(Kind::Request);
    }
    let (owner, name) = path.strip_prefix("tonic::transport::")?.rsplit_once("::")?;
    let made = TRANSPORT.contains(&owner.rsplit("::").next()?) && ENDPOINTS.contains(&name);
    (made && !(owner.ends_with("Channel") && name == "new")).then_some(Kind::Endpoint)
}

pub fn built(view: &View, call: u32) -> bool {
    let mut at = call;
    loop {
        let Some(access) = view.parent(at).filter(|outer| view.kind(*outer) == "field_expression") else {
            return false;
        };
        let Some(next) = view
            .parent(access)
            .filter(|outer| view.kind(*outer) == "call_expression")
        else {
            return false;
        };
        if callee(view, next) == Some("build") {
            return true;
        }
        at = next;
    }
}

pub fn in_a_browser(view: &View, node: u32) -> bool {
    if Path::new(&view.file.path)
        .iter()
        .rev()
        .take(2)
        .any(|part| matches!(part.to_str(), Some("wasm" | "wasm.rs")))
    {
        return true;
    }
    std::iter::successors(Some(node), |at| view.parent(*at)).any(|item| {
        attributes(view, item)
            .iter()
            .any(|one| one.contains("cfg(") && one.contains("wasm") && !one.contains("not("))
    })
}

pub fn in_test_code(view: &View, node: u32) -> bool {
    in_test(view, node)
        || std::iter::successors(Some(node), |at| view.parent(*at)).any(|item| is_test(&attributes(view, item)))
}

pub fn message(kind: Kind, path: &str) -> String {
    let forever = "so a server that stops answering keeps the request forever.";
    match kind {
        Kind::Client | Kind::Builder => format!(
            "`{path}` here gives a client with no time limit, {forever} Set `.timeout(..)`, or `.connect_timeout(..)` \
             and `.read_timeout(..)` for long downloads."
        ),
        Kind::Get if path.starts_with("reqwest") => format!(
            "`{path}` sends the request with no time limit and has no place to set one, {forever} Build one \
             `reqwest::Client` with `.timeout(..)`, or `.connect_timeout(..)` and `.read_timeout(..)` for long \
             downloads, and send the request with it."
        ),
        Kind::Get | Kind::Request => format!(
            "`{path}` sends the request with no limit on the answer, {forever} Set a timeout on the request, or build \
             one `ureq::Agent` with a time limit and send the request with it."
        ),
        Kind::Endpoint => format!(
            "`{path}` here connects with no time limit, so a server that stops answering keeps every call forever. Set \
             `.timeout(..)` on the endpoint, or a limit on each request."
        ),
    }
}
