//! What a call does in the frame analysis: it feeds the lambdas it is given, writes into its receiver or
//! arguments, and hands on request data and objects.
use super::super::super::super::bytecode::code::InvokeDynamic;
use super::super::super::super::bytecode::code::opcodes::{INVOKEINTERFACE, INVOKESTATIC, INVOKEVIRTUAL};
use super::super::super::super::bytecode::descriptor;
use super::super::super::super::bytecode::pool::{Const, Member};
use super::super::flow::aliases::{self, Holder};
use super::super::flow::{Call, Flow, Ids, LAMBDA, SOURCE, Target, id};
use super::{FlowInterpreter, one};

const LAMBDA_FACTORY: &str = "java/lang/invoke/LambdaMetafactory";
const H_INVOKEVIRTUAL: u8 = 5;
const H_INVOKEINTERFACE: u8 = 9;
const PREDICATES: [&str; 11] = [
    "filter",
    "anyMatch",
    "allMatch",
    "noneMatch",
    "takeWhile",
    "dropWhile",
    "peek",
    "removeIf",
    "sorted",
    "min",
    "max",
];

/// A call instruction and the values it takes, its receiver first.
pub struct Invoked<'c> {
    pub at: usize,
    pub opcode: u8,
    pub member: &'c Member,
    pub values: &'c [Flow],
}

impl Invoked<'_> {
    fn is_instance(&self) -> bool {
        self.opcode != INVOKESTATIC
    }
}

impl FlowInterpreter<'_, '_> {
    pub fn invoke(&mut self, call: &Invoked) -> Flow {
        let (owner, name, values) = (&*call.member.owner, &*call.member.name, call.values);
        let returned = descriptor::size(descriptor::returns(&call.member.desc));
        self.feed_lambdas(call.at, values, &aliases::data_of(values));
        if let Some(source) = self.flows.library.source(owner, name) {
            let source = format!("{SOURCE}{source}");
            self.flow.sources.insert(id(source.clone()));
            return Flow::tainted(returned, one(source));
        }
        if name == "<init>" {
            let created = aliases::created(&values[..1]);
            self.flow
                .store(call.at.to_string(), "new", &created, &aliases::taint_of(values, 1));
            return Flow::of(1);
        }
        self.write_into(call);
        let mut taint = if PREDICATES.contains(&name) {
            aliases::data_of(values)
        } else {
            aliases::taint_of(values, 0)
        };
        let held = if self.flows.is_project_class(owner) {
            self.call_project(call, &mut taint)
        } else {
            self.call_library(call);
            Ids::new()
        };
        if descriptor::returns(&call.member.desc) == "V" {
            return Flow::of(1);
        }
        let library = &self.flows.library;
        if (call.is_instance() && library.is_accessor(owner, name)) || library.is_identity(owner, name) {
            return Flow {
                size: returned,
                sets: values[0].sets.clone(),
            };
        }
        Flow::new(returned, taint, held)
    }

    /// The write of a library call into its receiver or into one of its arguments.
    fn write_into(&mut self, call: &Invoked) {
        let (owner, name, values) = (&*call.member.owner, &*call.member.name, call.values);
        let library = &self.flows.library;
        let at = call.at.to_string();
        if call.is_instance() && library.is_mutator(owner, name) {
            self.flow
                .store(at.clone(), name, values[0].alias(), &aliases::taint_of(values, 1));
            self.flow.keyed_by(&at, library.key_of(owner, name, values));
        }
        if let Some(target) = library.static_target(owner, name).and_then(|index| values.get(index)) {
            self.flow.store(at, name, target.alias(), &aliases::taint_of(values, 0));
        }
    }

    /// A call into the run's classes: the objects its targets return; the request data they read joins `taint`.
    fn call_project(&mut self, call: &Invoked, taint: &mut Ids) -> Ids {
        let dispatch = call.opcode == INVOKEVIRTUAL || call.opcode == INVOKEINTERFACE;
        let target = Target::new(call.member, dispatch);
        self.flow.call(call.at, Call::new(target.clone()), call.values);
        let mut held = Ids::new();
        for (declaring, target) in self.flows.targets(&target) {
            let holder = Holder {
                owner: &declaring,
                stateful: &|name| self.flows.is_stateful(name),
            };
            held.extend(holder.held(&target.returns, call.values, call.is_instance()));
            taint.extend(target.return_sources.iter().cloned());
            self.flow.sources.extend(target.return_sources.iter().cloned());
        }
        held
    }

    fn call_library(&mut self, call: &Invoked) {
        let values = call.values;
        let created = aliases::created(values);
        if !created.is_empty() {
            self.flow.store(
                format!("{}:into", call.at),
                &call.member.name,
                &created,
                &aliases::data_of(values),
            );
        }
        if let Some(kind) = self.created_receiver(call) {
            let target = Target {
                owner: kind.into(),
                ..Target::new(call.member, false)
            };
            self.flow.call(call.at, Call::new(target), values);
        }
    }

    fn created_receiver(&self, call: &Invoked) -> Option<String> {
        let receiver = call.values.first().filter(|_| call.is_instance())?;
        let kinds = receiver.alias().iter().filter_map(|found| self.new_types.get(&**found));
        kinds
            .into_iter()
            .find(|kind| self.flows.is_project_class(kind))
            .cloned()
    }

    pub fn dynamic(&mut self, at: usize, call: &InvokeDynamic, values: &[Flow]) -> Flow {
        let returned = descriptor::size(descriptor::returns(&call.desc));
        self.feed_lambdas(at, values, &aliases::data_of(values));
        let made = match call.arguments.get(1) {
            Some(Const::Handle(target)) if &*call.bootstrap.member.owner == LAMBDA_FACTORY => {
                let bound = target.tag == H_INVOKEVIRTUAL || target.tag == H_INVOKEINTERFACE;
                self.lambda(format!("{LAMBDA}{at}"), Target::new(&target.member, bound), values)
            }
            _ => Ids::new(),
        };
        Flow::new(returned, aliases::taint_of(values, 0), made)
    }

    /// The lambda made from a method, when what it does can matter: a method of the run, or a library method bound
    /// to a receiver it writes into.
    fn lambda(&mut self, made: String, target: Target, values: &[Flow]) -> Ids {
        if self.flows.is_project_class(&target.owner) {
            self.flow.lambda(made.clone(), Call::new(target), values);
            return one(made);
        }
        let receiver = values.first().filter(|_| target.dispatch);
        let Some(receiver) = receiver.filter(|_| self.flows.library.is_mutator(&target.owner, &target.name)) else {
            return Ids::new();
        };
        self.bound_receivers.insert(made.clone(), receiver.alias().clone());
        self.bound_names.insert(made.clone(), target.name.to_string());
        one(made)
    }

    fn feed_lambdas(&mut self, at: usize, values: &[Flow], taint: &Ids) {
        let lambdas: Ids = values
            .iter()
            .flat_map(|value| value.alias().iter().filter(|found| found.starts_with(LAMBDA)).cloned())
            .collect();
        if !lambdas.is_empty() {
            self.flow.feed(at, &lambdas, taint);
        }
        for made in &lambdas {
            if let (Some(receivers), Some(name)) = (self.bound_receivers.get(&**made), self.bound_names.get(&**made)) {
                self.flow.store(format!("{at}:{made}"), name, receivers, taint);
            }
        }
    }
}
