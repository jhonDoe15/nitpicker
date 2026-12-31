//! FindSecBugs' detectors that judge a call by what it is, without following values, each measured on test code:
//! ImproperHandlingUnicodeDetector (`unicode`) and ErrorMessageExposureDetector (`exposure`).
mod exposure;
mod unicode;
mod written;

use super::Context;
use super::idioms::compiled;
use tree_sitter::Node;

const PATTERNS: &[&str] = &[unicode::PATTERN, exposure::PATTERN];

pub fn misused<'a>(context: &Context<'a>, declared: &[Node<'a>]) {
    if !context.wants(PATTERNS)
        || ![unicode::MARKS, exposure::MARKS]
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
        for method in &compiled(context, &own, class) {
            unicode::check(context, &own, method);
            exposure::check(context, &own, method);
        }
    }
}
