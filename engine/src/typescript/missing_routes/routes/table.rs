use super::disk::Disk;
use super::handlers::{Accepted, of_page, of_route};
use crate::typescript::missing_routes::code::Modules;

#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Static(String),
    Prefix(String),
    Dynamic(String),
    CatchAll(String),
    OptionalCatchAll(String),
}

pub enum Kind {
    Route(Accepted),
    Other,
}

pub struct Endpoint {
    pub pattern: Vec<Node>,
    pub kind: Kind,
    pub file: String,
}

const MADE: [&str; 7] = [
    "opengraph-image",
    "twitter-image",
    "icon",
    "apple-icon",
    "sitemap",
    "robots",
    "manifest",
];

fn node(name: &str) -> Node {
    let inside = |open: &str, close: &str| name.strip_prefix(open).and_then(|rest| rest.strip_suffix(close));
    if let Some(value) = inside("[[...", "]]") {
        Node::OptionalCatchAll(value.to_string())
    } else if let Some(value) = inside("[...", "]") {
        Node::CatchAll(value.to_string())
    } else if let Some(value) = inside("[", "]") {
        Node::Dynamic(value.to_string())
    } else {
        Node::Static(name.replace("%5F", "_"))
    }
}

fn stem<'n>(name: &'n str, extensions: &[String]) -> Option<&'n str> {
    let longest = extensions
        .iter()
        .filter(|ending| name.ends_with(&format!(".{ending}")))
        .max_by_key(|e| e.len());
    longest.map(|ending| &name[..name.len() - ending.len() - 1])
}

fn app_endpoint(modules: &Modules, disk: &Disk, file: &str, under: &str, extensions: &[String]) -> Option<Endpoint> {
    let mut folders: Vec<&str> = under.split('/').collect();
    let name = folders.pop()?;
    let is_private = |folder: &&str| folder.starts_with('_') || folder.starts_with("(.");
    if folders.iter().any(is_private) {
        return None;
    }
    let shown = folders.iter().filter(|folder| !folder.starts_with('@'));
    let shown = shown.filter(|folder| !(folder.starts_with('(') && folder.ends_with(')')));
    let mut pattern: Vec<Node> = shown.map(|folder| node(folder)).collect();
    let kind = match stem(name, extensions) {
        Some("route") => Kind::Route(of_route(modules, &disk.root.join(file))),
        Some("page") => Kind::Other,
        _ => {
            let made = MADE.iter().find(|made| name.starts_with(*made))?;
            pattern.push(Node::Prefix(made.to_string()));
            Kind::Other
        }
    };
    Some(Endpoint {
        pattern,
        kind,
        file: file.to_string(),
    })
}

fn pages_endpoint(modules: &Modules, disk: &Disk, file: &str, under: &str, extensions: &[String]) -> Option<Endpoint> {
    let under = stem(under, extensions).filter(|_| !file.ends_with(".d.ts"))?;
    let mut names: Vec<&str> = under.split('/').collect();
    if matches!(names.as_slice(), [only] if ["_app", "_document", "_error"].contains(only)) {
        return None;
    }
    let is_api = names.first() == Some(&"api");
    if names.last() == Some(&"index") {
        names.pop();
    }
    let kind = match is_api {
        true => Kind::Route(of_page(modules, &disk.root.join(file))),
        false => Kind::Other,
    };
    Some(Endpoint {
        pattern: names.into_iter().map(node).collect(),
        kind,
        file: file.to_string(),
    })
}

fn files_under<'d>(disk: &'d Disk, folder: &'d str) -> impl Iterator<Item = (&'d str, &'d str)> {
    disk.files
        .iter()
        .filter_map(move |file| Some((file.as_str(), file.strip_prefix(folder)?)))
}

fn fixed(under: &str) -> Vec<Node> {
    under.split('/').map(|name| Node::Static(name.to_string())).collect()
}

pub fn endpoints(modules: &Modules, disk: &Disk, app: &str, extensions: &[String]) -> Vec<Endpoint> {
    let at_root = ["app/", "pages/"]
        .iter()
        .any(|name| disk.has_under(&format!("{app}{name}")));
    let source = if at_root { app.to_string() } else { format!("{app}src/") };
    let mut found = Vec::new();
    for (file, under) in files_under(disk, &format!("{source}app/")) {
        found.extend(app_endpoint(modules, disk, file, under, extensions));
    }
    for (file, under) in files_under(disk, &format!("{source}pages/")) {
        found.extend(pages_endpoint(modules, disk, file, under, extensions));
    }
    for (file, under) in files_under(disk, &format!("{app}public/")) {
        found.push(Endpoint {
            pattern: fixed(under),
            kind: Kind::Other,
            file: file.to_string(),
        });
    }
    for (file, under) in files_under(disk, &format!("{app}api/")) {
        let name = under.rsplit_once('.').map_or(under, |(name, _)| name);
        let name = name.strip_suffix("/index").unwrap_or(name);
        let pattern = std::iter::once("api").chain(name.split('/')).map(node).collect();
        found.push(Endpoint {
            pattern,
            kind: Kind::Other,
            file: file.to_string(),
        });
    }
    found
}
