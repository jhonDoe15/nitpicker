//! The parse and semantic errors that make a file `!parse`: those typescript-estree also refuses. The TypeScript
//! parser leaves `await` and `yield` placement, redeclarations, class members declared twice and private names
//! outside a class to the type checker, so a file with only those errors is linted. That includes `??` mixed with
//! `&&` or `||`, as long as oxc's recovery builds the tree TypeScript builds.
//! It leaves the early errors the semantic checker finds (`super` and `break` placement, a `delete` of a name in
//! strict code, abstract members outside an abstract class and the like) to its own checker too; oxc builds the same
//! tree and bindings for those, so they are allowed as well.
mod redeclarations;
mod refusals;
mod syntax;
mod type_templates;

use crate::typescript::ParsedFile;
use oxc_semantic::SemanticBuilderReturn;

const PLACEMENTS: [&str; 9] = [
    "Logical expressions and coalesce expressions cannot be mixed",
    "`await` is only allowed within async functions and at the top levels of modules",
    "`for await` loops are only allowed within async functions and at the top levels of modules",
    "A 'yield' expression is only allowed in a generator body.",
    "Cannot use `await` as an identifier in an async context",
    "Cannot use `yield` as an identifier in a generator context",
    "An accessibility modifier cannot be used with a private identifier.",
    "Statements are not allowed in ambient contexts.",
    "JSX attributes must only be assigned a non-empty 'expression'.",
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

const CHECKER_ERRORS: [&str; 13] = [
    "Delete of an unqualified identifier in strict mode.",
    "Illegal 'use strict' directive in function with non-simple parameter list",
    "Multiple constructor implementations are not allowed.",
    "Super calls are not permitted outside constructors or in nested functions inside constructors.",
    "'super' can only be referenced in members of derived classes or object literal expressions.",
    "'super' can only be referenced in a derived class.",
    "Illegal break statement",
    "Illegal continue statement: no surrounding iteration statement",
    "Use of undefined label",
    "Abstract methods can only appear within an abstract class.",
    "Abstract properties can only appear within an abstract class.",
    "Function implementation is missing or not immediately following the declaration.",
    "An export assignment cannot be used in a module with other exported elements",
];

pub use syntax::Verdict;

/// Whether typescript-estree refuses the parsed file: a parse error other than an `await` or `yield` placement, or
/// syntax its own checks reject. A file oxc read as a script that ESLint reads as a module is to be parsed again.
pub fn parsed(file: &ParsedFile) -> Verdict {
    if file.panicked {
        let too_deep = file
            .errors
            .first()
            .filter(|error| *error == crate::engine::guard::TOO_DEEP);
        return Verdict::Refused(too_deep.cloned().unwrap_or_else(|| "the parser gave up".to_string()));
    }
    let type_templates = || type_templates::only_in_literal_types(file.program);
    let allowed = |error: &&String| {
        PLACEMENTS.contains(&error.as_str()) || error.as_str() == type_templates::BAD_ESCAPE && type_templates()
    };
    if let Some(error) = file.errors.iter().find(|error| !allowed(error)) {
        return Verdict::Refused(error.clone());
    }
    if refusals::refused(file.program, file.text) {
        return Verdict::Refused("syntax typescript-estree refuses".to_string());
    }
    syntax::verdict(file.program, file.text, file.path)
}

/// The message of the first semantic diagnostic typescript-estree would also refuse.
pub fn refused(built: &SemanticBuilderReturn) -> Option<String> {
    if built.diagnostics.is_empty() {
        return None;
    }
    let allowed = redeclarations::shared_redeclarations(&built.semantic);
    let members = redeclarations::class_member_names(&built.semantic);
    built
        .diagnostics
        .iter()
        .find(|diagnostic| {
            let spans: Vec<u32> = diagnostic
                .labels
                .iter()
                .filter_map(|label| u32::try_from(label.offset()).ok())
                .collect();
            let redeclared = diagnostic.message.ends_with("has already been declared");
            let message = diagnostic.message.as_ref();
            let placement = CHECKED_PLACEMENTS.contains(&message)
                || CHECKER_ERRORS.contains(&message)
                || message.starts_with("`let` cannot be declared as a variable name inside of a `")
                || message.starts_with("Private field '")
                    && message.ends_with("must be declared in an enclosing class")
                || message.starts_with("Private identifier '")
                    && message.ends_with("is not allowed outside class bodies");
            let twice = matches!(spans[..], [first, again] if members.contains(&first) && members.contains(&again));
            !(placement
                || redeclared && (twice || matches!(spans[..], [first, again] if allowed.contains(&(first, again)))))
        })
        .map(|diagnostic| diagnostic.message.to_string())
}
