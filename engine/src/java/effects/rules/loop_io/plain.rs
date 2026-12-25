use super::made::Reading;
use super::pure::pure_library;
use super::runs;
use crate::java::bytecode::class::Method;
use crate::java::bytecode::code::opcodes::{IRETURN, RETURN};
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::Member;
use crate::java::effects::classes::index::ACC_INTERFACE;
use crate::java::effects::classes::store::Loaded;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::program::{Program, is_abstract};
use std::collections::{BTreeSet, HashSet};

const IO_NAMED: &[&str] = &[
    "Repository",
    "Repo",
    "Dao",
    "DAO",
    "Client",
    "Connection",
    "Statement",
    "EntityManager",
    "Gateway",
    "Api",
    "API",
    "Template",
];
const DEEPEST: usize = 3;
const UNADVISING: &[&str] = &[
    "Ljava/lang/Deprecated;",
    "Ljava/lang/FunctionalInterface;",
    "Lorg/springframework/stereotype/",
    "Ljakarta/inject/",
    "Ljavax/inject/",
];

const BOOTSTRAPS: &[&str] = &[
    "java/lang/invoke/LambdaMetafactory",
    "java/lang/invoke/StringConcatFactory",
    "java/lang/runtime/ObjectMethods",
    "java/lang/runtime/SwitchBootstraps",
];

struct Plain<'a> {
    program: &'a Program,
    open: BTreeSet<String>,
}

pub fn plain_body(program: &Program, call: &Member) -> Option<Vec<String>> {
    let simple = call.owner.rsplit(['/', '$']).next().unwrap_or(&call.owner);
    let named = IO_NAMED.iter().any(|end| simple.ends_with(end));
    let mut plain = Plain {
        program,
        open: BTreeSet::new(),
    };
    (named && plain.body(call, 0)).then(|| plain.open.into_iter().collect())
}

impl Plain<'_> {
    fn body(&mut self, call: &Member, depth: usize) -> bool {
        let (program, owner, name, desc) = (self.program, &*call.owner, &*call.name, &*call.desc);
        let Some((declaring, method)) = program.declaration(owner, name, desc) else {
            return false;
        };
        let interface = declaring.class.access & ACC_INTERFACE != 0;
        if depth > DEEPEST || interface || is_abstract(declaring.method(method)) {
            return false;
        }
        let overridden = program.index.implementations(owner).iter().any(|below| {
            let found = program.declaration(&below.class.name, name, desc);
            found.is_none_or(|(other, _)| other.class.name != declaring.class.name)
        });
        if overridden {
            return false;
        }
        let flow = program.flow(&declaring, method);
        if flow.external {
            let compiled = program.index.imported(&declaring.class.name).is_some();
            if !compiled || !self.runs_as_written(owner, &declaring, &flow) {
                return false;
            }
            if !program.sealed(owner, name, desc) {
                self.open.insert(format!("{}#{name}{desc}", declaring.class.name));
            }
        }
        let (mut pending, mut seen) = (vec![flow], HashSet::new());
        while let Some(body) = pending.pop() {
            if !seen.insert(body.id) {
                continue;
            }
            let lambdas = program.lambdas(&body);
            let mut references = lambdas.iter().filter_map(|lambda| lambda.reference.as_ref());
            let known = |target: &Member| !body.external || Reading::new(program).receiver_free(target);
            if !only_known_bootstraps(&body)
                || !self.calls(&body, depth)
                || !references.all(|target| known(target) && self.quiet(target, depth))
            {
                return false;
            }
            pending.extend(lambdas.iter().flat_map(|lambda| lambda.bodies.iter().cloned()));
        }
        true
    }

    fn calls(&mut self, body: &MethodFlow, depth: usize) -> bool {
        let known = |at: usize, call: &Member| {
            !body.external || !pure_library(&call.owner) || Reading::new(self.program).in_memory(body, at)
        };
        let mut calls = (0..body.len()).filter_map(|at| body.call(at).map(|call| (at, call)));
        let all_known = calls.all(|(at, call)| known(at, call));
        all_known
            && (0..body.len())
                .filter_map(|at| body.call(at))
                .all(|call| self.quiet(call, depth))
    }

    fn quiet(&mut self, call: &Member, depth: usize) -> bool {
        let direct = || runs::direct(self.program, &call.owner, &call.name, &call.desc);
        (pure_library(&call.owner) && direct().is_none()) || self.body(call, depth + 1)
    }

    fn runs_as_written(&self, owner: &str, declaring: &Loaded, flow: &MethodFlow) -> bool {
        let returns = (0..flow.len()).any(|at| (IRETURN..=RETURN).any(|opcode| flow.is(at, opcode)));
        let index = &self.program.index;
        let (above, higher) = (index.ancestors(owner), index.ancestors(&declaring.class.name));
        let kinds = above
            .order
            .iter()
            .chain(&higher.order)
            .map(|kind| &**kind)
            .chain([owner, &declaring.class.name]);
        let mut written = kinds.filter(|kind| !pure_library(kind));
        flow.analyzed() && returns && written.all(|kind| self.unadvised(kind, flow.def()))
    }

    fn unadvised(&self, kind: &str, called: &Method) -> bool {
        let Some(header) = self.program.index.library(kind) else {
            return false;
        };
        let Some(class) = header.class() else { return false };
        let parameters = descriptor::parameters(&called.desc);
        let same = |method: &&Method| method.name == called.name && descriptor::parameters(&method.desc) == parameters;
        let methods = class
            .methods
            .iter()
            .filter(same)
            .flat_map(|method| &method.visible_annotations);
        let mut annotations = class.visible_annotations.iter().chain(methods);
        annotations.all(|found| UNADVISING.iter().any(|known| found.desc.starts_with(known)))
    }
}

fn only_known_bootstraps(body: &MethodFlow) -> bool {
    let mut dynamic = (0..body.len()).filter_map(|at| body.dynamic(at));
    !body.external || dynamic.all(|call| BOOTSTRAPS.contains(&&*call.bootstrap.member.owner))
}
