//! `scanDomEvidence`: whether a file's own text shows it uses the DOM, may load something that does, and which
//! modules it loads. Types are skipped. The compiler's tree is walked in the ESTree-shaped view.
mod modules;
mod names;
mod stubs;

use crate::typescript::rules::support::view::{Node, View};
use modules::{bare, is_dom_package, is_opaque_module_call, module_specifier, property_string};
use std::collections::HashSet;
use stubs::{Stub, stubbed_global_of, test_api_names, unwrapped};

pub struct Evidence {
    pub uses_dom: bool,
    pub opaque: bool,
    pub specifiers: Vec<String>,
}

const GLOBAL_OBJECTS: [&str; 3] = ["globalThis", "global", "self"];
const NODE_NAVIGATOR_MEMBERS: [&str; 5] = ["hardwareConcurrency", "language", "languages", "platform", "userAgent"];
const TYPE_KINDS: &[&str] = &[
    "TSInterfaceDeclaration",
    "TSTypeAliasDeclaration",
    "TSAnyKeyword",
    "TSBigIntKeyword",
    "TSBooleanKeyword",
    "TSIntrinsicKeyword",
    "TSNeverKeyword",
    "TSNullKeyword",
    "TSNumberKeyword",
    "TSObjectKeyword",
    "TSStringKeyword",
    "TSSymbolKeyword",
    "TSUndefinedKeyword",
    "TSUnknownKeyword",
    "TSVoidKeyword",
    "TSThisType",
    "TSTypeReference",
    "TSTypePredicate",
    "TSTypeQuery",
    "TSTypeLiteral",
    "TSArrayType",
    "TSTupleType",
    "TSOptionalType",
    "TSRestType",
    "TSUnionType",
    "TSIntersectionType",
    "TSConditionalType",
    "TSInferType",
    "TSParenthesizedType",
    "TSTypeOperator",
    "TSIndexedAccessType",
    "TSMappedType",
    "TSLiteralType",
    "TSTemplateLiteralType",
    "TSFunctionType",
    "TSConstructorType",
    "TSImportType",
    "TSNamedTupleMember",
    "TSTypeAnnotation",
    "TSClassImplements",
    "TSInterfaceHeritage",
    "TSInstantiationExpression",
];

struct Scan<'t> {
    text: &'t str,
    declared: HashSet<String>,
    apis: HashSet<String>,
    evidence: Evidence,
    imports: Vec<(u32, String)>,
}

/// The object and property of a member access, written with a dot or a string in brackets.
fn member_access<'v>(text: &str, node: Node<'v>) -> Option<(Node<'v>, String)> {
    let (object, property) = (node.node("object")?, node.node("property")?);
    match node.kind() {
        "MemberExpression" if node.flag("computed") => Some((object, property_string(text, node, property)?)),
        "MemberExpression" => Some((object, property.name()?.into_owned())),
        "JSXMemberExpression" => Some((object, property.name()?.into_owned())),
        _ => None,
    }
}

fn is_dom_member(text: &str, node: Node) -> bool {
    let Some((object, name)) = member_access(text, node) else {
        return false;
    };
    let object = unwrapped(object);
    let named = object.is("Identifier") || object.is("JSXIdentifier");
    let Some(text) = object.name().filter(|_| named) else {
        return false;
    };
    if GLOBAL_OBJECTS.contains(&text.as_ref()) {
        return names::is_dom_global(&name);
    }
    text == "navigator" && !NODE_NAVIGATOR_MEMBERS.contains(&name.as_str())
}

fn is_global_reference(node: Node, declared: &HashSet<String>) -> bool {
    let root_of_member = node.is("JSXIdentifier")
        && node.parent().is_some_and(|parent| {
            (parent.is("JSXMemberExpression") && parent.node("object") == Some(node)) || parent.is("JSXNamespacedName")
        });
    if !(node.is("Identifier") || root_of_member) {
        return false;
    }
    let Some(name) = node.name() else { return false };
    if declared.contains(name.as_ref()) || (node.is("Identifier") && names::is_name_position(node)) {
        return false;
    }
    if name == "navigator" {
        let accessed = node.parent().is_some_and(|parent| {
            parent.is("MemberExpression")
                && !parent.flag("computed")
                && parent.node("object") == Some(node)
                && bare(parent, node)
        });
        return !accessed;
    }
    names::is_dom_global(&name)
}

fn is_type_position(node: Node) -> bool {
    TYPE_KINDS.contains(&node.kind())
}

impl Scan<'_> {
    fn note(&mut self, node: Node) {
        let imported = module_specifier(self.text, node);
        let stubbed = stubbed_global_of(node, &self.apis);
        let touches = imported
            .as_ref()
            .is_some_and(|import| import.forced || is_dom_package(&import.specifier))
            || stubbed == Some(Stub::Dom)
            || is_dom_member(self.text, node)
            || is_global_reference(node, &self.declared);
        self.evidence.opaque =
            self.evidence.opaque || is_opaque_module_call(self.text, node) || stubbed == Some(Stub::Opaque);
        self.evidence.uses_dom = self.evidence.uses_dom || touches;
        if let Some(import) = imported {
            self.imports.push((node.start(), import.specifier));
        }
    }

    fn visit(&mut self, node: Node) {
        if is_type_position(node) {
            return;
        }
        self.note(node);
        for child in node.children() {
            self.visit(child);
        }
    }
}

pub fn scan(view: &View, text: &str) -> Evidence {
    let mut scan = Scan {
        text,
        declared: names::declared_names(view),
        apis: test_api_names(view),
        evidence: Evidence {
            uses_dom: false,
            opaque: false,
            specifiers: Vec::new(),
        },
        imports: Vec::new(),
    };
    scan.visit(view.program());
    scan.imports.sort_by_key(|(start, _)| *start);
    scan.evidence.specifiers = scan.imports.into_iter().map(|(_, specifier)| specifier).collect();
    scan.evidence
}
