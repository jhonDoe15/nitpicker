//! Java's side of the shared rule concepts (`crate::context::concepts`): its answers over the PMD-shaped tree and its
//! API names. A rule names its concept in the `sharedConcept` property and keeps its name and message.
use crate::context::concepts::{Call, Syntax, host_port, newline_split};
use crate::java::pmd::coded::ctx::{Ctx, Hit};
use crate::java::pmd::coded::{Port, hit};
use regex::Regex;
use std::sync::LazyLock;

pub const PROPERTY: &str = "sharedConcept";

const UNITS: &[&str] = &[
    "MethodDeclaration",
    "ConstructorDeclaration",
    "LambdaExpression",
    "Initializer",
];
const FILE_READS: &[&str] = &["readString", "readFileToString", "readAllBytes"];
const BYTE_READS: &[&str] = &["readAllBytes", "readFileToByteArray", "readBytes"];
const TEXT_STEPS: &[&str] = &["trim", "strip", "stripTrailing", "stripLeading"];

static HOST_PORT_AWARE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"^"[\[\]]"$"#).expect("pattern"));
static NEWLINE_AWARE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\\r|\\R|\\u2028").expect("pattern"));

const HOST_PORT: host_port::Table = host_port::Table {
    header_readers: &["getHeader", "getHeaderString", "getFirst"],
    header_holder: None,
    authority_getters: &["getAuthority", "getRawAuthority"],
    slicers: &["substring", "subSequence"],
    aware: &HOST_PORT_AWARE,
};

const NEWLINE_SPLIT: newline_split::Table = newline_split::Table {
    newline: r"\n",
    search_arguments: Some(1),
    comment: None,
    max_values: 2,
    aware: &NEWLINE_AWARE,
};

struct Java<'c, 'm, 'a, 't>(&'c Ctx<'m, 'a, 't>);

impl Java<'_, '_, '_, '_> {
    fn unit(&self, node: u32) -> Option<u32> {
        self.0.enclosing(node, UNITS)
    }

    fn method(&self, node: u32) -> Option<String> {
        self.0.is(node, "MethodCall").then(|| self.0.method_name(node))
    }

    fn assigns(&self, unit: u32, name: &str) -> bool {
        let ctx = self.0;
        ctx.below(unit).any(|id| {
            ctx.is(id, "AssignmentExpression")
                && ctx
                    .nth(id, 0)
                    .is_some_and(|target| self.variable(target).as_deref() == Some(name))
        })
    }

    fn names(&self, node: u32) -> String {
        let ctx = self.0;
        let names: Vec<String> = std::iter::once(node)
            .chain(ctx.below(node))
            .flat_map(|id| [ctx.text(id, "Name"), ctx.text(id, "MethodName")])
            .filter(|name| !name.is_empty())
            .collect();
        names.join(".")
    }
}

impl Syntax for Java<'_, '_, '_, '_> {
    type Node = u32;

    fn calls(&self) -> Vec<Call<u32>> {
        self.0
            .all("MethodCall")
            .iter()
            .filter_map(|&node| self.call(node))
            .collect()
    }

    fn call(&self, node: u32) -> Option<Call<u32>> {
        let method = self.method(node)?;
        let receiver = self.0.qualifier(node)?;
        Some(Call {
            node,
            receiver,
            method,
            arguments: self.0.arguments(node),
        })
    }

    fn variable(&self, node: u32) -> Option<String> {
        self.0.is(node, "VariableAccess").then(|| self.0.text(node, "Name"))
    }

    fn getter(&self, node: u32) -> Option<String> {
        self.method(node).filter(|_| self.0.arguments(node).is_empty())
    }

    fn member(&self, node: u32) -> Option<(Option<u32>, String)> {
        self.0
            .is(node, "FieldAccess")
            .then(|| (self.0.qualifier(node), self.0.text(node, "Name")))
    }

    fn property(&self, node: u32) -> Option<(u32, String)> {
        self.member(node).and_then(|(owner, name)| Some((owner?, name)))
    }

    fn unwrap(&self, node: u32) -> u32 {
        node
    }

    fn resolve(&self, node: u32) -> Option<u32> {
        Some(node)
    }

    /// The initializers of the locals of that name anywhere in the method, each dropped when the method or lambda
    /// that declares it also assigns the name.
    fn bindings(&self, node: u32) -> Vec<u32> {
        let ctx = self.0;
        let Some(name) = self.variable(node) else {
            return Vec::new();
        };
        let Some(unit) = self.unit(node) else { return Vec::new() };
        ctx.below(unit)
            .filter(|id| ctx.is(*id, "LocalVariableDeclaration"))
            .flat_map(|declaration| ctx.kids_named(declaration, "VariableDeclarator"))
            .filter(|declarator| {
                ctx.kid(*declarator, "VariableId")
                    .is_some_and(|id| ctx.text(id, "Name") == name)
            })
            .filter(|declarator| !self.unit(*declarator).is_some_and(|owner| self.assigns(owner, &name)))
            .filter_map(|declarator| ctx.nth(declarator, 1))
            .collect()
    }

    fn literal(&self, node: u32) -> Option<String> {
        if !self.0.is(node, "StringLiteral") {
            return None;
        }
        let image = self.0.text(node, "Image");
        image.strip_prefix('"')?.strip_suffix('"').map(str::to_string)
    }

    fn constant(&self, node: u32) -> Option<String> {
        self.literal(node)
    }

    fn newline_pattern(&self, _node: u32) -> bool {
        false
    }

    fn header_call(&self, node: u32) -> Option<(String, Vec<String>)> {
        let method = self.method(node)?;
        let headers = self
            .0
            .arguments(node)
            .into_iter()
            .filter_map(|argument| self.literal(argument))
            .collect();
        Some((method, headers))
    }

    fn same(&self, first: u32, second: u32) -> bool {
        self.names(first) == self.names(second)
    }

    fn reads_file(&self, node: u32) -> bool {
        let ctx = self.0;
        let arguments = ctx.arguments(node);
        if ctx.is(node, "ConstructorCall") {
            let string = ctx
                .kid(node, "ClassType")
                .is_some_and(|kind| ctx.text(kind, "SimpleName") == "String");
            let bytes = arguments.first().and_then(|first| self.method(*first));
            return string && bytes.is_some_and(|method| BYTE_READS.contains(&method.as_str()));
        }
        let Some(method) = self.method(node) else { return false };
        let io_utils = || {
            let owner = ctx.nth(node, 0).filter(|owner| ctx.is(*owner, "TypeExpression"));
            owner
                .and_then(|owner| ctx.kid(owner, "ClassType"))
                .is_some_and(|kind| ctx.text(kind, "SimpleName") == "IOUtils")
        };
        FILE_READS.contains(&method.as_str())
            || method == "toString" && (1..=2).contains(&arguments.len()) && io_utils()
    }

    fn text_step(&self, node: u32) -> Option<u32> {
        let method = self.method(node)?;
        let step = TEXT_STEPS.contains(&method.as_str()) && self.0.arguments(node).is_empty();
        step.then(|| self.0.nth(node, 0)).flatten()
    }

    fn unit_mentions(&self, node: u32, aware: &Regex) -> bool {
        let ctx = self.0;
        self.unit(node).is_some_and(|unit| {
            ctx.below(unit)
                .any(|id| ctx.is(id, "StringLiteral") && aware.is_match(&ctx.text(id, "Image")))
        })
    }
}

fn host_port_split(ctx: &Ctx, out: &mut Vec<Hit>) {
    out.extend(host_port::find(&Java(ctx), &HOST_PORT).into_iter().map(hit));
}

fn newline_only_split(ctx: &Ctx, out: &mut Vec<Hit>) {
    out.extend(newline_split::find(&Java(ctx), &NEWLINE_SPLIT).into_iter().map(hit));
}

pub fn port(concept: &str) -> Option<Port> {
    match concept {
        "host-port-split" => Some(host_port_split),
        "newline-only-split" => Some(newline_only_split),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_concept_the_shipped_rules_name_resolves() {
        let ruleset = include_str!("../../../../../languages/java/gradle/pmd-main-ruleset.xml");
        let named: Vec<&str> = ruleset
            .split("<property name=\"sharedConcept\"")
            .skip(1)
            .filter_map(|rest| rest.split("value=\"").nth(1)?.split('"').next())
            .collect();
        assert_eq!(named.len(), 2);
        assert!(named.iter().all(|concept| super::port(concept).is_some()), "{named:?}");
    }
}
