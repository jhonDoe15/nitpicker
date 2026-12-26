//! Calls that run no code of others: reading methods of strings, lists, maps and sets, a few globals, and functions
//! of the same file whose one expression is silent itself.
use super::Reader;
use crate::typescript::rules::equal_forms::conditions::{declared_function, is_array, is_map_or_set, is_plain_object};
use crate::typescript::rules::equal_forms::origins::hides_missing;
use crate::typescript::rules::repeated_runs::{is_function, member_name};
use crate::typescript::rules::repeated_work::is_global;
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::types::tables::type_flags;

const TEXT_READS: [&str; 17] = [
    "at",
    "charAt",
    "charCodeAt",
    "codePointAt",
    "endsWith",
    "includes",
    "indexOf",
    "lastIndexOf",
    "slice",
    "startsWith",
    "substring",
    "toLowerCase",
    "toString",
    "toUpperCase",
    "trim",
    "trimEnd",
    "trimStart",
];
const LIST_READS: [&str; 4] = ["at", "includes", "indexOf", "lastIndexOf"];
const LIST_QUESTIONS: [&str; 5] = ["every", "filter", "find", "findIndex", "some"];
const NUMBER_QUESTIONS: [&str; 4] = ["isFinite", "isInteger", "isNaN", "isSafeInteger"];

impl<'a> Reader<'a> {
    fn are_primitive(&self, arguments: &[Node<'a>]) -> bool {
        arguments
            .iter()
            .all(|argument| self.reads(*argument) && self.is_primitive(*argument))
    }

    fn reads_global(&self, owner: &str, method: &str, arguments: &[Node<'a>]) -> bool {
        match (owner, method) {
            ("Math", "random") => false,
            ("Math", _) => arguments
                .iter()
                .all(|argument| self.reads(*argument) && self.is_number(*argument)),
            ("Number", method) => NUMBER_QUESTIONS.contains(&method) && self.are_primitive(arguments),
            ("Array", "isArray") => arguments.iter().all(|argument| self.reads(*argument)),
            ("Object", "hasOwn") => self.asks_own_key(arguments),
            _ => false,
        }
    }

    fn asks_own_key(&self, arguments: &[Node<'a>]) -> bool {
        let [object, key] = arguments else { return false };
        let has_key = self.reads(*key) && self.is_primitive(*key);
        has_key && self.is_there(*object) && is_plain_object(self.facts, *object)
    }

    /// `/text/.test(value)` on a pattern written in place, without a flag that makes it remember its position.
    fn tests_pattern(&self, object: Node<'a>, method: &str, arguments: &[Node<'a>]) -> bool {
        let Value::Node(regex) = object.get("regex") else {
            return false;
        };
        let flags = object.view.at(regex).text("flags").unwrap_or_default().into_owned();
        method == "test"
            && !flags.contains(['g', 'y'])
            && matches!(arguments, [value] if self.reads(*value) && self.is_text(*value))
    }

    fn asks_list(&self, method: &str, arguments: &[Node<'a>]) -> bool {
        if LIST_READS.contains(&method) {
            return arguments.iter().all(|argument| self.reads(*argument));
        }
        LIST_QUESTIONS.contains(&method)
            && matches!(arguments, [callback] if is_function(*callback) && self.runs_silently(*callback))
    }

    fn reads_method(&self, callee: Node<'a>, arguments: &[Node<'a>]) -> bool {
        let (Some(object), Some(method)) = (callee.node("object"), member_name(callee)) else {
            return false;
        };
        if object.is("Identifier") && is_global(self.facts.scopes, object) {
            return object
                .name()
                .is_some_and(|name| self.reads_global(&name, &method, arguments));
        }
        if object.is("Literal") && self.tests_pattern(object, &method, arguments) {
            return true;
        }
        if !self.is_present(callee, object) {
            return false;
        }
        let Some(owners) = self.owners(object, callee.flag("optional")) else {
            return false;
        };
        let is_text = owners.iter().all(|owner| owner.flags & type_flags::STRING_LIKE != 0);
        (is_text && TEXT_READS.contains(&method.as_str()) && self.are_primitive(arguments))
            || (is_array(self.facts, object) && self.asks_list(&method, arguments))
            || (matches!(method.as_str(), "has" | "get")
                && is_map_or_set(self.facts, object)
                && arguments.iter().all(|argument| self.reads(*argument)))
    }

    /// A function of this file, called with plain arguments.
    fn follows(&self, callee: Node<'a>, arguments: &[Node<'a>]) -> bool {
        let Some(function) = declared_function(self.facts, callee).filter(|_| self.hops > 0) else {
            return false;
        };
        let inner = Reader {
            hops: self.hops - 1,
            ..*self
        };
        let given =
            |argument: Node<'a>| self.reads(argument) && (self.may_throw || !hides_missing(self.facts, argument));
        arguments.iter().all(|argument| given(*argument)) && inner.runs_silently(function)
    }

    pub(super) fn reads_call(&self, call: Node<'a>) -> bool {
        let Some(callee) = call.node("callee").filter(|_| !call.flag("optional")) else {
            return false;
        };
        let arguments = call.nodes("arguments");
        if callee.is("MemberExpression") {
            return self.reads_method(callee, &arguments);
        }
        if !callee.is("Identifier") {
            return false;
        }
        if is_global(self.facts.scopes, callee) {
            return match callee.name().as_deref() {
                Some("Boolean") => arguments.iter().all(|argument| self.reads(*argument)),
                Some("String" | "Number") => self.are_primitive(&arguments) && !arguments.is_empty(),
                _ => false,
            };
        }
        self.follows(callee, &arguments)
    }
}
