//! `ClassScanner`: one class file against the signatures, visiting what ASM's `ClassReader` visits in its order, so
//! that violations come out grouped and ordered as the tool prints them.
mod checks;
mod members;

use super::lookup::Meta;
use super::report::{Violation, settle};
use crate::java::bytecode::class::{ACC_DEPRECATED, ClassFile};
use crate::java::bytecode::extras::Extras;
pub use checks::Checker;
use std::collections::{HashMap, HashSet};

const DEPRECATED: &str = "Ljava/lang/Deprecated;";
const DEPRECATED_CLASS: &str = "java/lang/Deprecated";

pub struct Scan<'a> {
    pub checker: &'a Checker<'a>,
    pub class: &'a ClassFile,
    pub extras: &'a Extras,
    pub suppress: &'a [String],
    violations: Vec<Violation>,
    group: u32,
    suppressed: HashSet<u32>,
    lambdas: HashMap<(String, String), u32>,
    class_suppressed: bool,
}

fn binary(internal: &str) -> String {
    internal.replace('/', ".")
}

pub(super) fn describes(desc: &str) -> String {
    let element = desc.trim_start_matches('[');
    let dimensions = desc.len() - element.len();
    let name = match element.as_bytes().first() {
        Some(b'L') => binary(element[1..].trim_end_matches(';')),
        Some(code) => primitive(*code).to_string(),
        None => String::new(),
    };
    format!("{name}{}", "[]".repeat(dimensions))
}

fn primitive(code: u8) -> &'static str {
    match code {
        b'Z' => "boolean",
        b'B' => "byte",
        b'C' => "char",
        b'D' => "double",
        b'F' => "float",
        b'I' => "int",
        b'J' => "long",
        b'S' => "short",
        _ => "void",
    }
}

impl<'a> Scan<'a> {
    pub fn new(checker: &'a Checker<'a>, class: &'a ClassFile, extras: &'a Extras, suppress: &'a [String]) -> Scan<'a> {
        let violations = Vec::new();
        Scan {
            checker,
            class,
            extras,
            suppress,
            violations,
            group: 0,
            suppressed: HashSet::new(),
            lambdas: HashMap::new(),
            class_suppressed: false,
        }
    }

    pub(super) fn matches_suppress(&self, internal: &str) -> bool {
        let wanted = binary(internal);
        self.suppress.iter().any(|name| *name == wanted)
    }

    pub(super) fn report(
        &mut self,
        found: Option<String>,
        location: String,
        line: i32,
        target: Option<(String, String)>,
    ) {
        if let Some(message) = found {
            self.violations.push(Violation {
                group: self.group,
                target,
                message,
                location,
                line,
            });
        }
    }

    fn class_annotations(&mut self, deprecated: bool) {
        let class = self.class;
        let listed = class
            .visible_annotations
            .iter()
            .chain(&class.invisible_annotations)
            .map(|annotation| &annotation.desc);
        for desc in listed.map(|desc| desc.to_string()) {
            if deprecated && desc == DEPRECATED {
                continue;
            }
            self.class_suppressed |= self.matches_suppress(desc.get(1..).unwrap_or_default().trim_end_matches(';'));
            let found = self.checker.annotation(&desc);
            self.report(found, "annotation on class declaration".into(), -1, None);
        }
        for desc in self.extras.class.iter() {
            let found = self.checker.annotation(desc);
            self.report(found, "type annotation on class declaration".into(), -1, None);
        }
    }

    pub fn run(mut self) -> Vec<Violation> {
        let meta = Meta::of(self.class, false);
        let found = self
            .checker
            .ancestors(&meta, false, false, &mut |ancestor, as_interface, previous| {
                if previous && ancestor.non_portable() {
                    return checks::Flow::Next;
                }
                let what = if as_interface { "interface" } else { "class" };
                self.checker
                    .class_use(&ancestor.name, what)
                    .map_or(checks::Flow::Next, checks::Flow::Found)
            });
        self.report(found, "class declaration".into(), -1, None);
        let deprecated = self.class.access & ACC_DEPRECATED != 0;
        if deprecated {
            self.class_suppressed |= self.matches_suppress(DEPRECATED_CLASS);
            let found = self.checker.type_name(DEPRECATED_CLASS);
            self.report(found, "deprecation on class declaration".into(), -1, None);
        }
        self.class_annotations(deprecated);
        self.records();
        self.fields();
        self.methods();
        if self.class_suppressed {
            return Vec::new();
        }
        settle(self.violations, &self.lambdas, &self.suppressed)
    }
}
