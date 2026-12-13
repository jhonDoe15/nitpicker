//! eslint-plugin-functional 10.0.1 rules the preset enables with their default options, ported (MIT): they ran as
//! JS plugin rules in oxlint. Each reports whole nodes of the ESTree-shaped view under the plugin's own id.
pub mod immutable;

use super::Context;

const NO_LET: &str = "functional/no-let";
const NO_CLASSES: &str = "functional/no-classes";
const NO_THIS: &str = "functional/no-this-expressions";

pub const RULES: [(&str, super::Rule); 3] = [(NO_CLASSES, check), (NO_LET, check), (NO_THIS, check)];

pub fn check(context: &mut Context) {
    let Some((view, _)) = context.estree else { return };
    let wanted = |rule: &str| context.selected.contains(&rule);
    let (no_let, no_classes, no_this) = (wanted(NO_LET), wanted(NO_CLASSES), wanted(NO_THIS));
    let mut found = Vec::new();
    for node in view.program().subtree() {
        let reported = match node.kind() {
            "VariableDeclaration" if no_let && node.text("kind").as_deref() == Some("let") => {
                Some((NO_LET, "Unexpected let, use const instead."))
            }
            "ClassDeclaration" | "ClassExpression" if no_classes => {
                Some((NO_CLASSES, "Unexpected class, use functions not classes."))
            }
            "ThisExpression" if no_this => Some((NO_THIS, "Unexpected this, use functions not classes.")),
            _ => None,
        };
        if let Some((rule, message)) = reported {
            found.push((rule, node.start(), node.end(), message));
        }
    }
    for (rule, start, end, message) in found {
        context.report_range(rule, start, Some(end), message.to_string());
    }
}
