//! `state/flow/FlowInterpreter.java` and `Instructions.java`: the frame analysis interpreter that follows request
//! data and object identities through one method and records its stores, calls, lambdas and returns.
use super::super::super::bytecode::analysis::{Analysed, Frame, Interpreter};
use super::super::super::bytecode::class::{ACC_STATIC, Method};
use super::super::super::bytecode::code::opcodes::{
    ANEWARRAY, ARETURN, ATHROW, CHECKCAST, D2L, DADD, DALOAD, DCONST_0, DCONST_1, DDIV, DMUL, DNEG, DREM, DSUB, F2D,
    F2L, GETFIELD, GETSTATIC, I2D, I2L, IALOAD, IF_ACMPNE, IF_ICMPEQ, IFEQ, IFLE, IFNONNULL, IFNULL, INVOKEINTERFACE,
    INVOKESTATIC, INVOKEVIRTUAL, L2D, LADD, LALOAD, LAND, LCONST_0, LCONST_1, LDC, LDIV, LMUL, LNEG, LOR, LREM, LSHL,
    LSHR, LSUB, LUSHR, LXOR, MONITORENTER, MONITOREXIT, NEW, NEWARRAY, PUTFIELD, PUTSTATIC, SALOAD, TABLESWITCH,
};
use super::super::super::bytecode::code::{Insn, Operand, TryCatch};
use super::super::super::bytecode::descriptor;
use super::super::super::bytecode::pool::Const;
use super::flow::{self, ARG, Call, Flow, Ids, LAMBDA, MethodFlow, NEW as CREATED, OUTER, SELF, SOURCE, id};
use super::flows::Flows;
use std::collections::HashMap;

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
const VALUES: [&str; 8] = [
    "Ljava/lang/Boolean;",
    "Ljava/lang/Byte;",
    "Ljava/lang/Character;",
    "Ljava/lang/Short;",
    "Ljava/lang/Integer;",
    "Ljava/lang/Long;",
    "Ljava/lang/Float;",
    "Ljava/lang/Double;",
];
const DOUBLE_WORDS: [u8; 30] = [
    LALOAD, DALOAD, LADD, DADD, LSUB, DSUB, LMUL, DMUL, LDIV, DDIV, LREM, DREM, LSHL, LSHR, LUSHR, LAND, LOR, LXOR,
    LNEG, DNEG, I2L, I2D, L2D, F2L, F2D, D2L, LCONST_0, LCONST_1, DCONST_0, DCONST_1,
];

/// The spilled locals of a Kotlin coroutine by continuation field name, kept over the passes of one method.
pub type Spilled = HashMap<String, Ids>;

pub struct FlowInterpreter<'f, 'a> {
    flow: MethodFlow,
    flows: &'f mut Flows<'a>,
    spilled: &'f mut Spilled,
    spilled_grew: bool,
    new_types: HashMap<String, String>,
    bound_receivers: HashMap<String, Ids>,
    bound_names: HashMap<String, String>,
    argument_of_local: Vec<usize>,
}

fn size_of(opcode: u8) -> u8 {
    if DOUBLE_WORDS.contains(&opcode) { 2 } else { 1 }
}

fn holds_data(desc: &str, flows: &Flows) -> bool {
    let object = desc.strip_prefix('L').and_then(|rest| rest.strip_suffix(';'));
    (object.is_some() || desc.starts_with('['))
        && !VALUES.contains(&desc)
        && !object.is_some_and(|name| flows.is_enum(name))
}

/// `Type.getType(desc).getInternalName()` of an object type.
fn internal_name(desc: &str) -> &str {
    desc.strip_prefix('L')
        .and_then(|rest| rest.strip_suffix(';'))
        .unwrap_or(desc)
}

fn one(found: impl Into<String>) -> Ids {
    Ids::from([id(found)])
}

impl<'f, 'a> FlowInterpreter<'f, 'a> {
    pub fn new(method: &Method, flow: MethodFlow, flows: &'f mut Flows<'a>, spilled: &'f mut Spilled) -> Self {
        let max_locals = method.code.as_ref().map_or(0, |code| usize::from(code.max_locals));
        let mut argument_of_local = vec![0; max_locals.max(1) + 2];
        let (mut local, mut argument) = (0, 0);
        if method.access & ACC_STATIC == 0 {
            argument_of_local[local] = argument;
            local += 1;
            argument += 1;
        }
        for kind in descriptor::arguments(&method.desc) {
            if local < argument_of_local.len() {
                argument_of_local[local] = argument;
                argument += 1;
            }
            local += usize::from(descriptor::size(kind));
        }
        FlowInterpreter {
            flow,
            flows,
            spilled,
            spilled_grew: false,
            new_types: HashMap::new(),
            bound_receivers: HashMap::new(),
            bound_names: HashMap::new(),
            argument_of_local,
        }
    }

    /// The method's flow and whether a spilled coroutine field gained taint in this pass.
    pub fn finish(self) -> (MethodFlow, bool) {
        (self.flow, self.spilled_grew)
    }

    fn stateful(&self) -> impl Fn(&str) -> bool + '_ {
        |name: &str| self.flows.is_stateful(name)
    }

    fn created(at: usize) -> Flow {
        let made = format!("{CREATED}{at}");
        Flow::new(1, one(made.clone()), one(made))
    }

    fn invoke(&mut self, at: usize, opcode: u8, owner: &str, name: &str, desc: &str, values: &[Flow]) -> Flow {
        let returned = descriptor::size(descriptor::returns(desc));
        let mut taint = if PREDICATES.contains(&name) {
            flow::data_of(values)
        } else {
            flow::taint_of(values, 0)
        };
        self.feed_lambdas(at, values, &flow::data_of(values));
        if let Some(source) = self.flows.library.source(owner, name) {
            let source = format!("{SOURCE}{source}");
            self.flow.sources.insert(id(source.clone()));
            return Flow::tainted(returned, one(source));
        }
        let instance = opcode != INVOKESTATIC;
        if name == "<init>" {
            let created = values[0]
                .alias()
                .iter()
                .filter(|found| found.starts_with(CREATED))
                .cloned()
                .collect();
            self.flow
                .store(at.to_string(), "new", &created, &flow::taint_of(values, 1));
            return Flow::of(1);
        }
        if instance && self.flows.library.is_mutator(owner, name) {
            self.flow
                .store(at.to_string(), name, values[0].alias(), &flow::taint_of(values, 1));
            self.flow
                .keyed_by(&at.to_string(), self.flows.library.key_of(owner, name, values));
        }
        if let Some(target) = self
            .flows
            .library
            .static_target(owner, name)
            .filter(|target| *target < values.len())
        {
            self.flow
                .store(at.to_string(), name, values[target].alias(), &flow::taint_of(values, 0));
        }
        let mut held = Ids::new();
        if self.flows.is_project_class(owner) {
            let dispatch = opcode == INVOKEVIRTUAL || opcode == INVOKEINTERFACE;
            self.flow.call(at, Call::new(owner, name, desc, dispatch), values);
            for (declaring, target) in self.flows.targets(owner, name, desc, dispatch) {
                held.extend(flow::held(
                    &target.returns,
                    values,
                    instance,
                    &declaring,
                    &self.stateful(),
                ));
                taint.extend(target.return_sources.iter().cloned());
                self.flow.sources.extend(target.return_sources.iter().cloned());
            }
        } else {
            let created = flow::created(values);
            if !created.is_empty() {
                self.flow
                    .store(format!("{at}:into"), name, &created, &flow::data_of(values));
            }
            if let Some(kind) = self.created_receiver(instance, values) {
                self.flow.call(at, Call::new(&kind, name, desc, false), values);
            }
        }
        if descriptor::returns(desc) == "V" {
            return Flow::of(1);
        }
        if (instance && self.flows.library.is_accessor(owner, name)) || self.flows.library.is_identity(owner, name) {
            return Flow {
                size: returned,
                sets: values[0].sets.clone(),
            };
        }
        if held.is_empty() {
            Flow::tainted(returned, taint)
        } else {
            Flow::new(returned, taint, held)
        }
    }

    fn created_receiver(&self, instance: bool, values: &[Flow]) -> Option<String> {
        if !instance {
            return None;
        }
        let kinds = values[0]
            .alias()
            .iter()
            .filter_map(|found| self.new_types.get(&**found));
        kinds
            .into_iter()
            .find(|kind| self.flows.is_project_class(kind))
            .cloned()
    }

    fn dynamic(
        &mut self,
        at: usize,
        call: &super::super::super::bytecode::code::InvokeDynamic,
        values: &[Flow],
    ) -> Flow {
        let returned = descriptor::size(descriptor::returns(&call.desc));
        let taint = flow::taint_of(values, 0);
        self.feed_lambdas(at, values, &flow::data_of(values));
        if &*call.bootstrap.member.owner == LAMBDA_FACTORY
            && let Some(Const::Handle(target)) = call.arguments.get(1)
        {
            let made = format!("{LAMBDA}{at}");
            let bound = target.tag == H_INVOKEVIRTUAL || target.tag == H_INVOKEINTERFACE;
            let member = &target.member;
            if self.flows.is_project_class(&member.owner) {
                self.flow.lambda(
                    made.clone(),
                    Call::new(&member.owner, &member.name, &member.desc, bound),
                    values,
                );
                return Flow::new(returned, taint, one(made));
            }
            if bound && !values.is_empty() && self.flows.library.is_mutator(&member.owner, &member.name) {
                self.bound_receivers.insert(made.clone(), values[0].alias().clone());
                self.bound_names.insert(made.clone(), member.name.to_string());
                return Flow::new(returned, taint, one(made));
            }
        }
        Flow::tainted(returned, taint)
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

impl Interpreter for FlowInterpreter<'_, '_> {
    type Value = Flow;

    fn new_value(&mut self, kind: Option<&str>) -> Flow {
        Flow::of(kind.map_or(1, descriptor::size))
    }

    fn new_parameter_value(&mut self, instance_method: bool, local: usize, kind: &str) -> Flow {
        let argument = format!("{ARG}{}", self.argument_of_local.get(local).copied().unwrap_or(0));
        let alias = if instance_method && local == 0 {
            Ids::from([id(SELF), id(argument.clone())])
        } else {
            one(argument.clone())
        };
        Flow::new(descriptor::size(kind), one(argument), alias)
    }

    fn new_exception_value(&mut self, _block: &TryCatch, _handler: &Frame<Flow>, _kind: &str) -> Flow {
        Flow::of(1)
    }

    fn new_operation(&mut self, at: usize, insn: &Insn) -> Analysed<Flow> {
        Ok(match (insn.opcode, &insn.operand) {
            (NEW, Operand::Type(kind)) => {
                self.new_types.insert(format!("{CREATED}{at}"), kind.to_string());
                Self::created(at)
            }
            (GETSTATIC, Operand::Field(field)) => Flow::new(
                descriptor::size(&field.desc),
                Ids::new(),
                Ids::from([flow::static_field(&field.owner, &field.name)]),
            ),
            (LDC, Operand::Ldc(constant)) => Flow::of(if matches!(constant, Const::Long(_) | Const::Double(_)) {
                2
            } else {
                1
            }),
            (opcode, _) => Flow::of(size_of(opcode)),
        })
    }

    fn copy_operation(&mut self, _at: usize, _insn: &Insn, value: &Flow) -> Analysed<Flow> {
        Ok(value.clone())
    }

    fn unary_operation(&mut self, at: usize, insn: &Insn, value: &Flow) -> Analysed<Flow> {
        let opcode = insn.opcode;
        if let (GETFIELD, Operand::Field(field)) = (opcode, &insn.operand) {
            let size = descriptor::size(&field.desc);
            if self.flows.is_continuation(&field.owner) {
                return Ok(Flow::tainted(
                    size,
                    self.spilled.get(&*field.name).cloned().unwrap_or_default(),
                ));
            }
            if field.name.starts_with("this$") && value.alias().contains(SELF) {
                return Ok(Flow::new(
                    1,
                    value.taint().clone(),
                    one(format!("{OUTER}{}", internal_name(&field.desc))),
                ));
            }
            let fields = flow::field_of(value.alias(), &field.owner, &field.name, &self.stateful());
            return Ok(Flow::new(size, value.taint().clone(), fields));
        }
        if let (PUTSTATIC, Operand::Field(field)) = (opcode, &insn.operand) {
            if holds_data(&field.desc, self.flows) {
                self.flow.store(
                    at.to_string(),
                    "=",
                    &Ids::from([flow::static_field(&field.owner, &field.name)]),
                    value.taint(),
                );
            }
            return Ok(Flow::of(1));
        }
        Ok(match opcode {
            NEWARRAY | ANEWARRAY => Self::created(at),
            CHECKCAST => value.clone(),
            IFEQ..=IFLE | TABLESWITCH..=ARETURN | ATHROW | MONITORENTER | MONITOREXIT | IFNULL | IFNONNULL => {
                Flow::of(1)
            }
            _ => Flow::tainted(size_of(opcode), value.taint().clone()),
        })
    }

    fn binary_operation(&mut self, at: usize, insn: &Insn, first: &Flow, second: &Flow) -> Analysed<Flow> {
        let opcode = insn.opcode;
        if let (PUTFIELD, Operand::Field(field)) = (opcode, &insn.operand) {
            if self.flows.is_continuation(&field.owner) {
                let held = self.spilled.entry(field.name.to_string()).or_default();
                let before = held.len();
                held.extend(second.taint().iter().cloned());
                self.spilled_grew |= held.len() != before;
            } else if holds_data(&field.desc, self.flows) {
                let targets = flow::field_of(first.alias(), &field.owner, &field.name, &self.stateful());
                self.flow.store(at.to_string(), "=", &targets, second.taint());
            }
            return Ok(Flow::of(1));
        }
        Ok(match opcode {
            IALOAD..=SALOAD => Flow {
                size: size_of(opcode),
                sets: first.sets.clone(),
            },
            IF_ICMPEQ..=IF_ACMPNE => Flow::of(1),
            _ => Flow::tainted(size_of(opcode), first.taint().union(second.taint()).cloned().collect()),
        })
    }

    fn ternary_operation(&mut self, at: usize, _insn: &Insn, values: [&Flow; 3]) -> Analysed<Flow> {
        self.flow
            .store(at.to_string(), "[]", values[0].alias(), values[2].taint());
        Ok(Flow::of(1))
    }

    fn nary_operation(&mut self, at: usize, insn: &Insn, values: &[Flow]) -> Analysed<Flow> {
        Ok(match &insn.operand {
            Operand::MultiNewArray { .. } => Self::created(at),
            Operand::Dynamic(call) => self.dynamic(at, call, values),
            Operand::Method(member) => self.invoke(at, insn.opcode, &member.owner, &member.name, &member.desc, values),
            _ => Flow::of(1),
        })
    }

    fn return_operation(&mut self, _at: usize, _insn: &Insn, value: &Flow, _expected: Option<&Flow>) -> Analysed<()> {
        self.flow
            .returns
            .extend(value.alias().iter().filter(|found| flow::returnable(found)).cloned());
        self.flow
            .return_sources
            .extend(value.taint().iter().filter(|found| found.starts_with(SOURCE)).cloned());
        Ok(())
    }

    fn merge(&mut self, first: &Flow, second: &Flow) -> Flow {
        first.merge(second)
    }
}
