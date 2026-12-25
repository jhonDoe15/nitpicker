use super::super::super::annotated::{carried, simple};
use super::super::super::values::names;
use super::locks::claims;
use crate::java::bytecode::annotations::Annotation;
use crate::java::bytecode::class::{ClassFile, Method};
use crate::java::bytecode::code::opcodes::MONITORENTER;
use crate::java::bytecode::descriptor;
use crate::java::effects::classes::annotations::{self, Annotated, internal_name};
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::program::Program;
use crate::java::effects::stale::value::target;
use regex::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;

const ASPECT: &str = "Lorg/aspectj/lang/annotation/Aspect;";
const ADVICE: &str = "Lorg/aspectj/lang/annotation/";
const ACC_ANNOTATION: u32 = 0x2000;
const OF_A_ROW: &[&str] = &["persistence/", "hibernate/", "springframework/data/"];
const DEEPEST: usize = 3;
static NAMED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"@(?:(?:annotation|within|target)\s*\(\s*)?([\w.$]+)").expect("annotations of a pointcut")
});

#[derive(Default)]
pub struct Guards {
    names: HashSet<String>,
    pub everywhere: bool,
}

fn names_a_lock(name: &str) -> bool {
    names::lock_type(simple(name)) && !OF_A_ROW.iter().any(|package| name.contains(package))
}

fn locks(program: &Program, flow: &MethodFlow, deep: usize) -> bool {
    let of_a_call = |index: usize| {
        let Some(call) = flow.call(index) else { return false };
        if names::lock(&call.name) || names::lock_type(simple(&call.owner)) || claims(call) {
            return true;
        }
        deep > 0 && target(program, call).is_some_and(|body| locks(program, &body, deep - 1))
    };
    let of_a_lambda = |body: &std::rc::Rc<MethodFlow>| deep > 0 && locks(program, body, deep - 1);
    (0..flow.len()).any(|index| flow.is(index, MONITORENTER) || of_a_call(index))
        || program
            .lambdas(flow)
            .iter()
            .any(|made| made.bodies.iter().any(of_a_lambda))
}

fn pointcuts(method: &Method) -> Vec<String> {
    let advice = method.annotations().filter(|one| one.desc.starts_with(ADVICE));
    advice
        .flat_map(|one| ["value", "pointcut"].map(|key| annotations::strings(Some(one), key)))
        .flatten()
        .collect()
}

impl Guards {
    pub fn of(program: &Program) -> Guards {
        let mut guards = Guards::default();
        for loaded in program.index.project_classes() {
            let class = &loaded.class;
            let own = || carried(&program.index, class.annotations());
            if class.access & ACC_ANNOTATION != 0 && own().iter().any(|name| names_a_lock(name)) {
                guards.names.insert(simple(&class.name).to_string());
            }
            let aspect = class.annotation(ASPECT).is_some();
            if aspect && program.bodies(loaded).iter().any(|body| locks(program, body, DEEPEST)) {
                guards.add(class);
            }
        }
        guards
    }

    fn add(&mut self, aspect: &ClassFile) {
        for method in &aspect.methods {
            let texts = pointcuts(method);
            for text in &texts {
                self.everywhere |= !text.contains('@') && text.contains('(') && text.contains('*');
                self.names
                    .extend(NAMED.captures_iter(text).map(|found| simple(&found[1]).to_string()));
            }
            if !texts.is_empty() {
                let kinds = descriptor::arguments(&method.desc);
                let kinds = kinds.iter().filter_map(|kind| descriptor::object_name(kind));
                let own = kinds.filter(|kind| !kind.starts_with("java/") && !kind.starts_with("org/aspectj/"));
                self.names.extend(own.map(|kind| simple(kind).to_string()));
            }
        }
    }

    pub fn hold<'a>(&self, mut annotations: impl Iterator<Item = &'a Annotation>) -> bool {
        annotations.any(|one| {
            let name = internal_name(&one.desc);
            names_a_lock(name) || self.names.contains(simple(name))
        })
    }
}
