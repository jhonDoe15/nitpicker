//! The parse and semantic errors that make a file `!parse`: those typescript-estree also refuses. The TypeScript
//! parser leaves `await` and `yield` placement, redeclarations, class members declared twice, private names outside
//! a class and `??` mixed with `&&` or `||` to the type checker, so a file with only those errors is linted, as long as ESLint's scope manager would see the same variables as oxc.
mod divergences;
mod redeclarations;
mod syntax;

use crate::typescript::ParsedFile;
use oxc_semantic::SemanticBuilderReturn;

const PLACEMENTS: [&str; 6] = [
    "Logical expressions and coalesce expressions cannot be mixed",
    "`await` is only allowed within async functions and at the top levels of modules",
    "`for await` loops are only allowed within async functions and at the top levels of modules",
    "A 'yield' expression is only allowed in a generator body.",
    "Cannot use `await` as an identifier in an async context",
    "Cannot use `yield` as an identifier in a generator context",
];

const CHECKED_PLACEMENTS: [&str; 8] = [
    "'using' declarations are not allowed at the top level of a script",
    "The keyword 'await' is reserved",
    "The keyword 'yield' is reserved",
    "await expression not allowed in formal parameter",
    "yield expression not allowed in formal parameter",
    "Cannot use await in class static initialization block",
    "Cannot use 'for await' in class static initialization block",
    "Cannot use 'await using' in class static initialization block",
];

pub use syntax::Verdict;

/// Whether typescript-estree refuses the parsed file: a parse error other than an `await` or `yield` placement, or
/// syntax its own checks reject. A file oxc read as a script that ESLint reads as a module is to be parsed again.
pub fn parsed(file: &ParsedFile) -> Verdict {
    if file.panicked || file.errors.iter().any(|error| !PLACEMENTS.contains(&error.as_str())) {
        return Verdict::Refused;
    }
    syntax::verdict(file.program, file.text, file.path)
}

pub fn refused(built: &SemanticBuilderReturn) -> bool {
    if divergences::differs(&built.semantic) {
        return true;
    }
    if built.diagnostics.is_empty() {
        return false;
    }
    let allowed = redeclarations::shared_redeclarations(&built.semantic);
    let members = redeclarations::class_member_names(&built.semantic);
    built.diagnostics.iter().any(|diagnostic| {
        let spans: Vec<u32> = diagnostic.labels.iter().filter_map(|label| u32::try_from(label.offset()).ok()).collect();
        let redeclared = diagnostic.message.ends_with("has already been declared");
        let message = diagnostic.message.as_ref();
        let placement = CHECKED_PLACEMENTS.contains(&message) || message.starts_with("Private identifier '") && message.ends_with("is not allowed outside class bodies");
        let twice = matches!(spans[..], [first, again] if members.contains(&first) && members.contains(&again));
        !(placement || redeclared && (twice || matches!(spans[..], [first, again] if allowed.contains(&(first, again)))))
    })
}

