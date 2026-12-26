//! `Layout.java`: package-by-feature layout. Rules `spring-layout` (no layer package, no stray class at the root),
//! `spring-feature-boundary` (a feature reaches another feature only through its top package) and
//! `spring-shared-pure` (`shared` holds no component, no entity and no reference to a feature).
use super::{CONFIGURATION, Classes, Report, is_generated, package_of};

const LAYOUT: &str = "spring-layout";
const FEATURE_BOUNDARY: &str = "spring-feature-boundary";
const SHARED_PURE: &str = "spring-shared-pure";
const APPLICATION: &str = "org.springframework.boot.autoconfigure.SpringBootApplication";
const PROPERTIES: &str = "org.springframework.boot.context.properties.ConfigurationProperties";
const SERVLET_INITIALIZER: &str = "org.springframework.boot.web.servlet.support.SpringBootServletInitializer";
const COMPONENT: &str = "org.springframework.stereotype.Component";
const SHARED: &str = "shared";
const LAYER_PACKAGES: &[&str] = &[
    "controller",
    "controllers",
    "service",
    "services",
    "repository",
    "repositories",
    "entity",
    "entities",
    "model",
    "models",
    "dto",
    "dtos",
    "dao",
    "daos",
    "util",
    "utils",
    "common",
    "web",
    "api",
    "rest",
    "resource",
    "resources",
    "persistence",
    "domain",
    "mapper",
    "mappers",
    "exception",
    "exceptions",
    "adapter",
    "adapters",
    "application",
    "infrastructure",
    "infra",
    "port",
    "ports",
    "usecase",
    "usecases",
    "helper",
    "helpers",
    "db",
    "database",
];

/// The longest package prefix the `@SpringBootApplication` classes share; none when there is no such class or
/// the prefix is the default package.
pub fn root_package(classes: &Classes) -> Option<String> {
    let applications = classes
        .main
        .keys()
        .filter(|name| classes.is_annotated_with(name, APPLICATION));
    let common = applications
        .map(|name| package_of(name).split('.').collect::<Vec<&str>>())
        .reduce(|common, segments| shared_start(&common, &segments))?;
    (!common.is_empty() && !common[0].is_empty()).then(|| common.join("."))
}

fn shared_start<'a>(left: &[&'a str], right: &[&str]) -> Vec<&'a str> {
    left.iter()
        .zip(right)
        .take_while(|(left, right)| left == right)
        .map(|(left, _)| *left)
        .collect()
}

fn is_layer(name: &str) -> bool {
    LAYER_PACKAGES.contains(&name)
}

pub(super) fn is_feature(name: &str) -> bool {
    name != SHARED && !is_layer(name)
}

/// The package segments below the root; none for a class outside it, an empty list at the root itself.
fn relative_path<'a>(class: &'a str, root: &str) -> Option<Vec<&'a str>> {
    let package = package_of(class);
    if package == root {
        return Some(Vec::new());
    }
    let rest = package.strip_prefix(root)?.strip_prefix('.')?;
    Some(rest.split('.').collect())
}

pub fn check(root: &str, report: &mut Report) {
    for name in report.classes.main.keys() {
        let Some(path) = relative_path(name, root).filter(|_| !is_generated(name)) else {
            continue;
        };
        match path.first() {
            None => root_class(name, report),
            Some(&SHARED) => shared_class(name, root, report),
            Some(layer) if is_layer(layer) => report.add(LAYOUT, name, layer),
            Some(feature) => feature_class(name, feature, root, report),
        }
    }
}

fn root_class(name: &str, report: &mut Report) {
    let classes = report.classes;
    let owner = classes.owner(name);
    if !allowed_at_root(classes, owner) && !(classes.is_file_facade(owner) && shares_file_with_allowed(classes, owner))
    {
        report.add(LAYOUT, name, "");
    }
}

fn allowed_at_root(classes: &Classes, owner: &str) -> bool {
    classes.meta_annotated(owner, CONFIGURATION)
        || classes.is_annotated_with(owner, PROPERTIES)
        || classes.is_assignable_to(owner, SERVLET_INITIALIZER)
}

fn shares_file_with_allowed(classes: &Classes, facade: &str) -> bool {
    let file = classes.source_file(facade);
    !file.is_empty()
        && classes.main.keys().any(|other| {
            other != facade
                && package_of(other) == package_of(facade)
                && classes.source_file(other) == file
                && allowed_at_root(classes, classes.owner(other))
        })
}

fn feature_class(name: &str, feature: &str, root: &str, report: &mut Report) {
    let classes = report.classes;
    if matches!(feature, "config" | "configuration") && classes.meta_annotated(classes.owner(name), CONFIGURATION) {
        return;
    }
    for target in &classes.main[name].references {
        if relative_path(target, root).is_some_and(|path| path.len() > 1 && is_feature(path[0]) && path[0] != feature) {
            report.add(FEATURE_BOUNDARY, name, target);
        }
    }
}

fn shared_class(name: &str, root: &str, report: &mut Report) {
    let classes = report.classes;
    if classes.meta_annotated(name, COMPONENT) || classes.is_entity(name) {
        report.add(SHARED_PURE, name, "");
    }
    for target in &classes.main[name].references {
        if relative_path(target, root).is_some_and(|path| !path.is_empty() && is_feature(path[0])) {
            report.add(SHARED_PURE, name, target);
        }
    }
}
