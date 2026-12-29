use super::address::{Address, address};
use super::elsewhere::{Config, Middleware, Source};
use super::requests::{Alt, Method, Request};
use super::routes::{Accepted, Endpoint, Kind, Node, Segment, lookup};
use std::collections::BTreeSet;

const ASSETS: [&str; 24] = [
    "avif",
    "css",
    "csv",
    "gif",
    "ico",
    "jpeg",
    "jpg",
    "js",
    "json",
    "map",
    "md",
    "mp3",
    "mp4",
    "otf",
    "pdf",
    "png",
    "svg",
    "ttf",
    "txt",
    "wasm",
    "webmanifest",
    "webp",
    "woff",
    "woff2",
];

pub struct App {
    pub folder: String,
    pub project: String,
    pub config: Config,
    pub endpoints: Vec<Endpoint>,
    pub middleware: Vec<Middleware>,
    pub hosted: Vec<Source>,
}

pub struct Others<'a> {
    pub apps: Vec<&'a App>,
    pub has_server: bool,
}

impl App {
    fn shown<'p>(&self, file: &'p str) -> &'p str {
        file.strip_prefix(&self.project).unwrap_or(file)
    }
}

pub struct Wrong {
    pub subject: String,
    pub message: String,
}

fn is_route_under(endpoint: &Endpoint, first: &str) -> bool {
    let starts = matches!(endpoint.pattern.first(), Some(Node::Static(name)) if name == first);
    starts && matches!(endpoint.kind, Kind::Route(_))
}

fn served_by_another(others: &Others, address: &Address) -> bool {
    others.apps.iter().any(|app| {
        let below = address.below(&app.config.base_path);
        let whole = std::iter::once(address.segments.as_slice()).chain(below);
        whole.into_iter().any(|segments| {
            lookup(&app.endpoints, segments)
                .iter()
                .any(|hit| matches!(hit.endpoint.kind, Kind::Route(_)))
        })
    })
}

fn value_name<'a>(app: &'a App, before: &[Segment], at: usize) -> &'a str {
    let beside = app.endpoints.iter().filter(|endpoint| {
        endpoint.pattern.len() > at
            && before
                .iter()
                .zip(&endpoint.pattern)
                .all(|(segment, node)| match (segment, node) {
                    (Segment::Text(text), Node::Static(name)) => text == name,
                    (Segment::Text(_), _) => false,
                    _ => true,
                })
    });
    let mut names = beside.filter_map(|endpoint| match &endpoint.pattern[at] {
        Node::Dynamic(name) => Some(name.as_str()),
        _ => None,
    });
    names.next().unwrap_or("id")
}

fn new_route(app: &App, first: &str, segments: &[Segment]) -> Option<String> {
    let routes: Vec<&Endpoint> = app
        .endpoints
        .iter()
        .filter(|each| is_route_under(each, first))
        .collect();
    let inside = |file: &'_ str| {
        let under = file.strip_prefix(&app.folder).unwrap_or(file);
        let source = if under.starts_with("src/") { "src/" } else { "" };
        (source, under[source.len()..].starts_with("app/"))
    };
    let beside = routes.iter().find(|each| inside(&each.file).1).or(routes.first())?;
    let (source, is_app) = inside(&beside.file);
    let names: Vec<String> = segments
        .iter()
        .enumerate()
        .map(|(at, segment)| match segment {
            Segment::Text(text) if is_app && text.starts_with('_') => format!("%5F{}", &text[1..]),
            Segment::Text(text) => text.clone(),
            _ => format!("[{}]", value_name(app, &segments[..at], at)),
        })
        .collect();
    let ending = beside.file.rsplit('.').next().unwrap_or("ts");
    let (folder, names) = (&app.folder, names.join("/"));
    Some(match is_app {
        true => format!("{folder}{source}app/{names}/route.{ending}"),
        false => format!("{folder}{source}pages/{names}.{ending}"),
    })
}

fn missing(app: &App, others: &Others, address: &Address, segments: &[Segment]) -> Option<Wrong> {
    let Some(Segment::Text(first)) = segments.first() else {
        return None;
    };
    let is_asset = match segments.last() {
        Some(Segment::Text(last)) => last
            .rsplit_once('.')
            .is_some_and(|(_, ending)| ASSETS.contains(&ending)),
        _ => false,
    };
    if is_asset || others.has_server || served_by_another(others, address) {
        return None;
    }
    let file = new_route(app, first, segments)?;
    let file = app.shown(&file);
    let subject = address.written();
    let message = format!(
        "No route serves `{subject}`, so this request always fails. Correct the address, or add the route as `{file}`."
    );
    Some(Wrong { subject, message })
}

fn listed(methods: &[String]) -> String {
    let quoted: Vec<String> = methods.iter().map(|method| format!("`{method}`")).collect();
    match quoted.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => quoted.concat(),
    }
}

fn refusing<'a>(app: &'a App, segments: &[Segment], method: &str) -> Option<(&'a str, &'a [String])> {
    let hits = lookup(&app.endpoints, segments);
    let all = hits.iter().all(|hit| match &hit.endpoint.kind {
        Kind::Route(accepted) => accepted.refuses(method),
        Kind::Other => false,
    });
    let endpoint = hits.iter().find(|hit| !hit.is_guessed).map(|_| hits[0].endpoint)?;
    match &endpoint.kind {
        Kind::Route(Accepted::Only(methods)) if all => Some((&endpoint.file, methods)),
        _ => None,
    }
}

fn refused(app: &App, address: &Address, segments: &[Segment], method: &str, is_fetch: bool) -> Option<Wrong> {
    let (file, accepted) = refusing(app, segments, method)?;
    let file = app.shown(file);
    let subject = format!("{method} {}", address.written());
    let start = format!("No route accepts `{subject}`, so this request always fails: ");
    let upper = method.to_ascii_uppercase();
    let rest = if is_fetch && upper != method && refusing(app, segments, &upper).is_none() {
        format!("`fetch` sends `{method}` as it is written, and method names are case-sensitive. Write `{upper}`.")
    } else if accepted.is_empty() {
        format!("`{file}` exports no function named after a method. Export `{method}` from that file.")
    } else {
        let send = if accepted.len() == 1 {
            "Send that"
        } else {
            "Send one of these"
        };
        format!(
            "`{file}` accepts only {}. {send}, or handle `{method}` in that file.",
            listed(accepted)
        )
    };
    Some(Wrong {
        subject,
        message: start + &rest,
    })
}

fn own<'a>(app: &App, address: &'a Address) -> Option<&'a [Segment]> {
    let segments = address
        .below(&app.config.base_path)
        .filter(|segments| !segments.is_empty())?;
    let sent_elsewhere = app.config.sources.iter().any(|source| source.covers(segments))
        || app.hosted.iter().any(|source| source.covers(&address.segments))
        || app.middleware.iter().any(|middleware| middleware.covers(segments));
    (!sent_elsewhere).then_some(segments)
}

fn keys<'a>(conditions: impl Iterator<Item = &'a (String, bool)>) -> BTreeSet<&'a str> {
    conditions.map(|(key, _)| key.as_str()).collect()
}

fn agree(left: &Alt, right: &[(String, bool)]) -> bool {
    left.conditions
        .iter()
        .all(|(key, holds)| right.iter().all(|(other, so)| other != key || so == holds))
}

pub fn judge(app: &App, others: &Others, request: &Request) -> Vec<Wrong> {
    let addresses: Vec<(&Alt, Address)> = request
        .addresses
        .iter()
        .filter_map(|alt| Some((alt, address(alt)?)))
        .collect();
    let mut found = Vec::new();
    let refusals: Vec<Vec<Option<Wrong>>> = addresses
        .iter()
        .map(|(alt, address)| {
            let segments = own(app, address);
            let of_method = |(method, conditions): &(Method, Vec<(String, bool)>)| match method {
                Method::Named(method) if agree(alt, conditions) => {
                    refused(app, address, segments?, method, request.is_fetch)
                }
                _ => None,
            };
            request.methods.iter().map(of_method).collect()
        })
        .collect();
    let of_addresses = keys(addresses.iter().flat_map(|(alt, _)| &alt.conditions));
    let of_methods = keys(request.methods.iter().flat_map(|(_, conditions)| conditions));
    let is_by_caller = of_addresses.iter().chain(&of_methods).any(|key| key.starts_with('?'));
    let are_unrelated = !of_addresses.is_subset(&of_methods) && !of_methods.is_subset(&of_addresses);
    let always = |row: usize, column: usize| {
        let compatible = |at: usize, method: usize| agree(addresses[at].0, &request.methods[method].1);
        let is_wrong = |at: usize, method: usize| !compatible(at, method) || refusals[at][method].is_some();
        (0..addresses.len()).all(|at| is_wrong(at, column)) || (0..request.methods.len()).all(|m| is_wrong(row, m))
    };
    let certain: Vec<(usize, usize)> = (0..addresses.len())
        .flat_map(|row| (0..request.methods.len()).map(move |column| (row, column)))
        .filter(|&(row, column)| refusals[row][column].is_some() && (!are_unrelated || always(row, column)))
        .collect();
    let always_refused = (0..addresses.len()).all(|row| {
        let compatible = |column: &usize| agree(addresses[row].0, &request.methods[*column].1);
        (0..request.methods.len())
            .filter(compatible)
            .all(|column| refusals[row][column].is_some())
    });
    for (row, refusal) in refusals.into_iter().enumerate() {
        for (column, wrong) in refusal.into_iter().enumerate() {
            let is_settled = !is_by_caller || always_refused;
            found.extend(wrong.filter(|_| is_settled && certain.contains(&(row, column))));
        }
    }
    let gone: Vec<Option<Wrong>> = addresses
        .iter()
        .map(|(_, address)| {
            let segments = own(app, address).filter(|segments| lookup(&app.endpoints, segments).is_empty());
            segments.and_then(|segments| missing(app, others, address, segments))
        })
        .collect();
    let is_always_gone = gone.iter().all(Option::is_some);
    let is_settled = |alt: &Alt| is_always_gone || alt.conditions.iter().all(|(key, _)| !key.starts_with('?'));
    let settled = gone.into_iter().zip(&addresses).filter(|(_, (alt, _))| is_settled(alt));
    found.extend(settled.filter_map(|(wrong, _)| wrong));
    found
}
