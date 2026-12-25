//! `readOptions`: which handlers an options object passes to a mutation hook or to one trigger call.
use crate::typescript::rules::support::view::Node;

const FAILURE_HANDLERS: &[&str] = &["onError", "onSettled", "throwOnError", "meta"];

#[derive(Clone, Copy, PartialEq)]
pub enum Options {
    Unknown,
    Handlers { success: bool, failure: bool },
}

const NONE: Options = Options::Handlers {
    success: false,
    failure: false,
};

pub fn read_options(node: Option<Node>) -> Options {
    let Some(node) = node else { return NONE };
    if !node.is("ObjectExpression") {
        return Options::Unknown;
    }
    let properties = node.nodes("properties");
    if properties.iter().any(|property| !property.is("Property")) {
        return Options::Unknown;
    }
    let names: Vec<String> = properties
        .iter()
        .filter(|property| !property.flag("computed"))
        .filter_map(|property| {
            property
                .node("key")
                .and_then(|key| key.name())
                .map(|name| name.into_owned())
        })
        .collect();
    Options::Handlers {
        success: names.iter().any(|name| name == "onSuccess"),
        failure: names.iter().any(|name| FAILURE_HANDLERS.contains(&name.as_str())),
    }
}
