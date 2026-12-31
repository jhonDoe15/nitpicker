//! FindSecBugs' detectors that judge a call by what it is, without following values, each measured on test code:
//! ImproperHandlingUnicodeDetector (`unicode`), ErrorMessageExposureDetector (`exposure`), AnonymousLdapDetector and
//! the two CORS detectors (`settings`), and UnsafeJacksonDeserializationDetector (`typing`).
mod exposure;
mod settings;
mod typing;
mod unicode;
mod written;

use super::Context;
use super::idioms::compiled;
use tree_sitter::Node;

const PATTERNS: &[&str] = &[
    unicode::PATTERN,
    exposure::PATTERN,
    settings::LDAP,
    settings::CORS,
    typing::PATTERN,
];

pub fn misused<'a>(context: &Context<'a>, declared: &[Node<'a>]) {
    if !context.wants(PATTERNS)
        || ![unicode::MARKS, exposure::MARKS, settings::MARKS, typing::MARKS]
            .concat()
            .iter()
            .any(|mark| context.file.text.contains(*mark))
    {
        return;
    }
    for class in declared.iter().copied() {
        let Some(own) = context.resolver.scope.names.get(&class.id()).cloned() else {
            continue;
        };
        typing::fields(context, &own, class);
        for method in &compiled(context, &own, class) {
            unicode::check(context, &own, method);
            exposure::check(context, &own, method);
            settings::check(context, &own, method);
            typing::check(context, &own, method);
        }
    }
}
