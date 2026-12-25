//! `moduleSpecifierOf`, `isOpaqueModuleCall` and the packages that mean a DOM, on the ESTree-shaped view. The
//! compiler's tree keeps parentheses, the view does not: a child that starts later than its parent is parenthesized.
use crate::typescript::rules::support::nodes::is_identifier;
use crate::typescript::rules::support::view::{Node, Value};
use regex::Regex;
use std::sync::LazyLock;

const STORYBOOK_RENDERERS: [&str; 2] = ["composeStories", "composeStory"];
const MODULE_MOCKS: [&str; 8] = [
    "mock",
    "doMock",
    "importActual",
    "importMock",
    "requireActual",
    "requireMock",
    "unstable_mockModule",
    "setMock",
];
const TEST_API_OBJECTS: [&str; 3] = ["vi", "vitest", "jest"];

static DOM_PACKAGES: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    [
        r"^@[A-Za-z0-9_-]+/testing-library(?:/|$)",
        r"^enzyme(?:-|$)",
        r"^@vue/test-utils$",
        r"^@open-wc/",
        r"^@angular/core/testing$",
        r"^@angular/platform-browser(?:-dynamic)?/testing$",
        r"^@storybook/test(?:/|$)",
        r"^(?:jest|vitest)-axe(?:/|$)",
        r"\.(?:vue|svelte|astro)$",
    ]
    .iter()
    .map(|pattern| Regex::new(pattern).expect("pattern"))
    .collect()
});

pub struct Import {
    pub specifier: String,
    pub forced: bool,
}

fn cooked(node: Node) -> Option<String> {
    let quasis = node.nodes("quasis");
    let [only] = quasis.as_slice() else { return None };
    match only.get("value") {
        Value::Node(index) => node.view.at(index).text("cooked").map(|text| text.into_owned()),
        _ => None,
    }
}

/// `ts.isStringLiteralLike` and its text.
pub fn string_like(node: Option<Node>) -> Option<String> {
    let node = node?;
    match node.kind() {
        "Literal" => node.text("value").map(|text| text.into_owned()),
        "TemplateLiteral" if node.nodes("expressions").is_empty() => cooked(node),
        _ => None,
    }
}

/// Whether the code between `from` and `to` opens more parentheses than the `own` ones of its construct: the
/// compiler's tree keeps a parenthesized string as a parenthesized expression, which is not string-like.
fn parenthesized(text: &str, from: u32, to: u32, own: usize) -> bool {
    let gap = text.get(from as usize..to as usize).unwrap_or("");
    let mut opens = 0;
    let mut rest = gap;
    while let Some(next) = rest.chars().next() {
        if let Some(after) = rest.strip_prefix("//") {
            rest = after.find('\n').map_or("", |end| &after[end..]);
        } else if let Some(after) = rest.strip_prefix("/*") {
            rest = after.find("*/").map_or("", |end| &after[end + 2..]);
        } else {
            opens += usize::from(next == '(');
            rest = &rest[next.len_utf8()..];
        }
    }
    opens > own
}

/// `string_like` for the first argument of a call or the source of an import call, unless it is parenthesized.
fn argument_string(text: &str, from: u32, argument: Option<Node>) -> Option<String> {
    let argument = argument?;
    if parenthesized(text, from, argument.start(), 1) {
        None
    } else {
        string_like(Some(argument))
    }
}

/// `string_like` for the property of a computed member access, unless it is parenthesized.
pub fn property_string(text: &str, member: Node, property: Node) -> Option<String> {
    let from = member.node("object").map_or(member.start(), |object| object.end());
    if parenthesized(text, from, property.start(), 0) {
        None
    } else {
        string_like(Some(property))
    }
}

fn arguments_from(call: Node) -> u32 {
    let callee_end = call.node("callee").map_or(call.start(), |callee| callee.end());
    call.node("typeArguments")
        .map_or(callee_end, |arguments| arguments.end().max(callee_end))
}

fn import_source_from(node: Node) -> u32 {
    node.start() + "import".len() as u32
}

pub fn bare(parent: Node, child: Node) -> bool {
    parent.start() == child.start()
}

pub fn is_dom_package(specifier: &str) -> bool {
    let testing_library = specifier
        .strip_prefix("@testing-library/")
        .is_some_and(|rest| !matches!(rest, "react-native" | "jest-native"));
    let react_dom = specifier == "react-dom"
        || specifier
            .strip_prefix("react-dom/")
            .is_some_and(|rest| !(rest.starts_with("server") || rest.starts_with("static")));
    testing_library || react_dom || DOM_PACKAGES.iter().any(|pattern| pattern.is_match(specifier))
}

fn first_argument(call: Node) -> Option<Node> {
    call.list("arguments").first().copied().flatten()
}

fn is_require(call: Node, callee: Node) -> bool {
    is_identifier(Some(callee), "require") && bare(call, callee)
}

fn is_test_api_module_call(callee: Node) -> bool {
    let object = callee.node("object");
    let property = callee.node("property").and_then(|property| property.name());
    object.is_some_and(|object| {
        object.is("Identifier")
            && bare(callee, object)
            && TEST_API_OBJECTS.contains(&object.name().as_deref().unwrap_or(""))
    }) && property.is_some_and(|name| MODULE_MOCKS.contains(&name.as_ref()))
}

fn is_node_test_module_mock(callee: Node) -> bool {
    if callee.node("property").and_then(|property| property.name()).as_deref() != Some("module") {
        return false;
    }
    let Some(receiver) = callee.node("object").filter(|receiver| bare(callee, *receiver)) else {
        return false;
    };
    if receiver.is("Identifier") {
        return receiver.name().as_deref() == Some("mock");
    }
    receiver.is("MemberExpression")
        && !receiver.flag("computed")
        && receiver
            .node("property")
            .and_then(|property| property.name())
            .as_deref()
            == Some("mock")
}

fn call_specifier(text: &str, call: Node) -> Option<String> {
    let callee = call.node("callee")?;
    if callee.is("Identifier") {
        return if is_require(call, callee) {
            argument_string(text, arguments_from(call), first_argument(call))
        } else {
            None
        };
    }
    let member = callee.is("MemberExpression") && !callee.flag("computed") && bare(call, callee);
    if member && (is_test_api_module_call(callee) || is_node_test_module_mock(callee)) {
        return argument_string(text, arguments_from(call), first_argument(call));
    }
    None
}

pub fn is_opaque_module_call(text: &str, node: Node) -> bool {
    match node.kind() {
        "ImportExpression" => argument_string(text, import_source_from(node), node.node("source")).is_none(),
        "CallExpression" => {
            let loads = node.node("callee").is_some_and(|callee| is_require(node, callee));
            loads
                && first_argument(node).is_some()
                && argument_string(text, arguments_from(node), first_argument(node)).is_none()
        }
        _ => false,
    }
}

fn is_type_only_import(node: Node) -> bool {
    if node.text("importKind").as_deref() == Some("type") {
        return true;
    }
    let specifiers = node.nodes("specifiers");
    !specifiers.is_empty()
        && specifiers
            .iter()
            .all(|specifier| specifier.is("ImportSpecifier") && specifier.text("importKind").as_deref() == Some("type"))
}

fn imported_name(specifier: Node) -> Option<String> {
    let imported = specifier.node("imported")?;
    if imported.is("Identifier") {
        imported.name().map(|name| name.into_owned())
    } else {
        string_like(Some(imported))
    }
}

fn import_source(node: Node) -> Option<Import> {
    let specifier = string_like(node.node("source")).filter(|_| !is_type_only_import(node))?;
    let renders = specifier.starts_with("@storybook/")
        && node
            .nodes("specifiers")
            .into_iter()
            .filter(|binding| binding.is("ImportSpecifier"))
            .filter_map(imported_name)
            .any(|name| STORYBOOK_RENDERERS.contains(&name.as_str()));
    Some(Import {
        specifier,
        forced: renders,
    })
}

pub fn module_specifier(text: &str, node: Node) -> Option<Import> {
    let plain = |specifier: Option<String>| {
        specifier.map(|specifier| Import {
            specifier,
            forced: false,
        })
    };
    match node.kind() {
        "ImportDeclaration" => import_source(node),
        "ExportAllDeclaration" | "ExportNamedDeclaration" => {
            let skipped = node.text("exportKind").as_deref() == Some("type");
            plain(string_like(node.node("source")).filter(|_| !skipped))
        }
        "TSImportEqualsDeclaration" => {
            let reference = node
                .node("moduleReference")
                .filter(|reference| reference.is("TSExternalModuleReference"));
            let skipped = node.text("importKind").as_deref() == Some("type");
            plain(string_like(reference.and_then(|reference| reference.node("expression"))).filter(|_| !skipped))
        }
        "CallExpression" => plain(call_specifier(text, node)),
        "ImportExpression" => plain(argument_string(text, import_source_from(node), node.node("source"))),
        _ => None,
    }
}
