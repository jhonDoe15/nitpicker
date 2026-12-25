//! The lookup members of the dependency-injection containers the rule knows (inversify, tsyringe, typedi, awilix,
//! NestJS), and the calls and option keys that register a factory with one.
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::server::Symbol;

pub struct ContainerApi {
    pub library: String,
    pub owner: &'static str,
    pub member: String,
    pub packages: &'static [&'static str],
}

struct Entry {
    packages: &'static [&'static str],
    owner: &'static str,
    members: &'static [&'static str],
}

const INVERSIFY_LOOKUPS: &[&str] = &[
    "get",
    "getAsync",
    "getAll",
    "getAllAsync",
    "getNamed",
    "getNamedAsync",
    "getAllNamed",
    "getAllNamedAsync",
    "getTagged",
    "getTaggedAsync",
    "getAllTagged",
    "getAllTaggedAsync",
    "resolve",
];
const CONTAINER_APIS: [Entry; 8] = [
    Entry {
        packages: &["inversify", "@inversifyjs/container"],
        owner: "Container",
        members: INVERSIFY_LOOKUPS,
    },
    Entry {
        packages: &["tsyringe"],
        owner: "DependencyContainer",
        members: &["resolve", "resolveAll"],
    },
    Entry {
        packages: &["typedi"],
        owner: "Container",
        members: &["get", "getMany"],
    },
    Entry {
        packages: &["typedi"],
        owner: "ContainerInstance",
        members: &["get", "getMany"],
    },
    Entry {
        packages: &["awilix"],
        owner: "AwilixContainer",
        members: &["resolve", "cradle"],
    },
    Entry {
        packages: &["@nestjs/core"],
        owner: "ModuleRef",
        members: &["get", "resolve", "create"],
    },
    Entry {
        packages: &["@nestjs/core"],
        owner: "NestApplicationContext",
        members: &["get", "resolve"],
    },
    Entry {
        packages: &["@nestjs/common"],
        owner: "INestApplicationContext",
        members: &["get", "resolve"],
    },
];
const INVERSIFY_REGISTRATIONS: [&str; 4] = ["toDynamicValue", "toFactory", "toProvider", "onActivation"];
const AWILIX_REGISTRATIONS: [&str; 3] = ["asFunction", "asClass", "asValue"];
const FACTORY_HOLDERS: [&str; 2] = ["set", "Service"];
const MODELED_SCOPE: &str = "@inversifyjs/";
const NODE_MODULES: &str = "/node_modules/";

pub fn is_modeled_package(specifier: &str) -> bool {
    CONTAINER_APIS.iter().any(|api| api.packages.contains(&specifier)) || specifier.starts_with(MODELED_SCOPE)
}

/// Whether a file's text names one of the modeled packages at all.
pub fn mentions_modeled_package(text: &str) -> bool {
    text.contains(MODELED_SCOPE)
        || CONTAINER_APIS
            .iter()
            .any(|api| api.packages.iter().any(|package| text.contains(package)))
}

pub fn is_registration_name(name: &str) -> bool {
    INVERSIFY_REGISTRATIONS.contains(&name) || AWILIX_REGISTRATIONS.contains(&name)
}

pub fn is_factory_holder_name(name: &str) -> bool {
    FACTORY_HOLDERS.contains(&name)
}

pub fn is_lookup_member_name(name: &str) -> bool {
    CONTAINER_APIS.iter().any(|api| api.members.contains(&name))
}

/// `packageOf`: the package of a file under the last `node_modules` of its path.
fn package_of(file: &str) -> Option<String> {
    let normalized = file.replace('\\', "/");
    let marker = normalized.rfind(NODE_MODULES)?;
    let mut parts = normalized[marker + NODE_MODULES.len()..].split('/');
    let (first, second) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
    Some(if first.starts_with('@') {
        format!("{first}/{second}")
    } else {
        first.to_string()
    })
}

fn declarations(types: &mut Types, symbol: &Symbol) -> Vec<At> {
    symbol
        .declarations
        .iter()
        .filter_map(|handle| At::of(types, handle))
        .collect()
}

/// `containerApiOf`: the container lookup a symbol is, by the class or interface that declares it and the package
/// that file belongs to.
pub fn container_api_of(types: &mut Types, symbol: Option<&Symbol>) -> Option<ContainerApi> {
    let symbol = symbol?;
    for declaration in declarations(types, symbol) {
        let owner = declaration
            .parent()
            .and_then(|parent| parent.child("name"))
            .and_then(|name| name.text());
        let Some(library) = package_of(&declaration.path) else {
            continue;
        };
        let api = CONTAINER_APIS
            .iter()
            .find(|entry| Some(entry.owner) == owner.as_deref() && entry.packages.contains(&library.as_str()));
        if let Some(api) = api.filter(|api| api.members.contains(&symbol.name.as_str())) {
            return Some(ContainerApi {
                library,
                owner: api.owner,
                member: symbol.name.clone(),
                packages: api.packages,
            });
        }
    }
    None
}

fn declared_in(types: &mut Types, symbol: Option<&Symbol>, names: &[&str], package: fn(&str) -> bool) -> bool {
    let Some(symbol) = symbol.filter(|symbol| names.contains(&symbol.name.as_str())) else {
        return false;
    };
    declarations(types, symbol)
        .iter()
        .any(|declaration| package(&package_of(&declaration.path).unwrap_or_default()))
}

pub fn is_registration_symbol(types: &mut Types, symbol: Option<&Symbol>) -> bool {
    declared_in(types, symbol, &INVERSIFY_REGISTRATIONS, |package| {
        package.starts_with("inversify") || package.starts_with(MODELED_SCOPE)
    }) || declared_in(types, symbol, &AWILIX_REGISTRATIONS, |package| package == "awilix")
}

pub fn is_factory_holder_symbol(types: &mut Types, symbol: Option<&Symbol>) -> bool {
    declared_in(types, symbol, &FACTORY_HOLDERS, |package| package == "typedi")
}

/// `displayedLibrary`: the first imported package that provides the lookup, or the package that declares it.
pub fn displayed_library(found: &ContainerApi, imported: &[String]) -> String {
    imported
        .iter()
        .find(|name| found.packages.contains(&name.as_str()))
        .cloned()
        .unwrap_or_else(|| found.library.clone())
}
