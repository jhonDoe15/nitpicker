//! SAML_IGNORE_COMMENTS, rebuilt from what SpotBugs 4.9.8 with FindSecBugs 1.14.0 reports on lab code:
//! `setIgnoreComments(false)` called on OpenSAML 2's `BasicParserPool` or `StaticBasicParserPool`, as the call names
//! the class (a subclass of them, or the parser pool of later OpenSAML versions, is no finding), with the constant
//! `false` (also through a local), at priority 1 on the line of the call.
use crate::engine::source::walk;
use crate::java::spotbugs::crypto::values::{Held, held};
use crate::java::spotbugs::{Context, place};
use crate::java::types::model::Type;
use tree_sitter::Node;

pub const PATTERNS: &[&str] = &["SAML_IGNORE_COMMENTS"];
const POOLS: &[&str] = &[
    "org.opensaml.xml.parse.BasicParserPool",
    "org.opensaml.xml.parse.StaticBasicParserPool",
];

fn ignores_comments(context: &Context, node: Node) -> bool {
    let Some(call) = context.resolver.resolve_call(node) else {
        return false;
    };
    let named = match &call.receiver {
        Type::Class(..) => call.receiver.erased().name(),
        _ => call.declaring.clone(),
    };
    let flag = call.method.parameters.len() == 1 && call.method.parameters[0].erased().name() == "boolean";
    let argument = node.child_by_field_name("arguments").and_then(|arguments| {
        arguments
            .named_children(&mut arguments.walk())
            .find(|part| !part.kind().ends_with("comment"))
    });
    let off = argument.is_some_and(|argument| matches!(held(context, argument), Held::Text(text) if text == "false"));
    call.method.name == "setIgnoreComments" && flag && POOLS.contains(&named.as_str()) && off
}

/// Reports the SAML parser pools of a file told to drop XML comments.
pub fn saml(context: &Context) {
    if !context.wants(PATTERNS) || !context.file.text.contains("setIgnoreComments") {
        return;
    }
    walk(context.file.tree.root_node(), |node| {
        if node.kind() != "method_invocation" || !ignores_comments(context, node) {
            return;
        }
        let line = crate::java::spotbugs::taint::lines::line(context, node);
        for label in place::methods(context, node) {
            let message =
                "Ignoring XML comments in Security Assertion Markup Language (SAML) may lead to authentication bypass"
                    .to_string();
            context.report_listed(
                "SAML_IGNORE_COMMENTS",
                node,
                line,
                message,
                place::function(&label),
                1,
                Vec::new(),
            );
        }
    });
}
