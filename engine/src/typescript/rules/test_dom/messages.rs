//! The five messages of `no-unused-dom-environment` and the choice between them.
use super::declared::Declared;
use super::is_dom_environment;

const EXCEPTION_HINT: &str = "An exception fits only when the file uses the DOM in a way nitpicker cannot see.";

pub struct Project<'a> {
    pub environment: &'a str,
    pub global_dom: Option<&'a str>,
    pub runner: &'a str,
}

fn directive_of(runner: &str) -> Option<&'static str> {
    match runner {
        "vitest" => Some("@vitest-environment"),
        "jest" => Some("@jest-environment"),
        _ => None,
    }
}

fn registrar(environment: &str) -> &'static str {
    match environment {
        "jsdom" => "global-jsdom/register",
        "happy-dom" => "@happy-dom/global-registrator",
        _ => "",
    }
}

fn setup_words(runner: &str) -> (&'static str, &'static str) {
    match runner {
        "mocha" => (
            "the Mocha `require` setup (.mocharc or the test script)",
            "a separate Mocha run",
        ),
        "node" => (
            "the `--import` or `--require` flags of the `node --test` script",
            "a separate `node --test` run",
        ),
        _ => ("the test setup", "a separate test run"),
    }
}

fn declared_message(declared: &Declared, project: &Project) -> String {
    let (environment, directive) = (&declared.name, &declared.directive);
    if !declared.is_directive {
        return format!(
            "This test file registers {environment} by importing `{directive}` but never uses the DOM. Remove the import. {EXCEPTION_HINT}"
        );
    }
    if is_dom_environment(project.environment) {
        return format!(
            "This test file declares {environment} but never uses the DOM, and the project default is a DOM environment too. Change the directive to `{directive} node`. {EXCEPTION_HINT}"
        );
    }
    format!(
        "This test file declares {environment} but never uses the DOM. Change the directive to `{directive} node` or remove it. {EXCEPTION_HINT}"
    )
}

fn project_message(project: &Project) -> String {
    let environment = project.environment;
    let directive = directive_of(project.runner);
    if let (None, Some(directive)) = (project.global_dom, directive) {
        return format!(
            "This test file runs in {environment}, the project default, but never uses the DOM. Add `/** {directive} node */` here, or default to node and add `/** {directive} {environment} */` to DOM tests. {EXCEPTION_HINT}"
        );
    }
    let setup = project.global_dom.unwrap_or_else(|| registrar(environment));
    let (place, separate) = setup_words(project.runner);
    format!(
        "This test file runs with {environment}, which {place} registers for every test file through `{setup}`, but never uses the DOM. Remove `{setup}` from {place}, then import it at the top of the test files that use the DOM, or move those files to {separate} that registers it. {EXCEPTION_HINT}"
    )
}

pub fn report(declared: Option<&Declared>, project: &Project) -> String {
    declared.map_or_else(
        || project_message(project),
        |declared| declared_message(declared, project),
    )
}
