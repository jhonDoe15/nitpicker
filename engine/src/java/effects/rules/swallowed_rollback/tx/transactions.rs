//! The transaction managers and templates of the application: which template joins the transaction around it, and
//! which manager name means the one used when none is named.
use super::attributes::Propagation;
use crate::java::bytecode::class::Method;
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::{GETFIELD, PUTFIELD};
use crate::java::bytecode::descriptor::{self, object_name};
use crate::java::bytecode::pool::Const;
use crate::java::effects::classes::annotations::{self, Annotated};
use crate::java::effects::classes::store::Loaded;
use crate::java::effects::flow::fixed::int_constant;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::Program;
use std::sync::Arc;

const BEAN: &str = "Lorg/springframework/context/annotation/Bean;";
const PRIMARY: &str = "Lorg/springframework/context/annotation/Primary;";
const QUALIFIER: &str = "Lorg/springframework/beans/factory/annotation/Qualifier;";
const OPERATIONS: &str = "org/springframework/transaction/support/TransactionOperations";
const MANAGER: &str = "org/springframework/transaction/PlatformTransactionManager";
const SETTERS: &[&str] = &["setPropagationBehavior", "setPropagationBehaviorName"];

struct Bean {
    name: String,
    primary: bool,
    class: Arc<Loaded>,
    method: usize,
}

fn beans(program: &Program, kind: &str) -> Vec<Bean> {
    let mut found = Vec::new();
    for class in program.index.project_classes() {
        for (at, method) in class.class.methods.iter().enumerate() {
            let Some(bean) = method.annotation(BEAN) else { continue };
            let makes = object_name(descriptor::returns(&method.desc));
            if !makes.is_some_and(|made| program.index.is_subtype(made, kind)) {
                continue;
            }
            let written =
                annotations::strings(Some(bean), "value").into_iter().chain(annotations::strings(Some(bean), "name"));
            let name = written.into_iter().next().unwrap_or_else(|| method.name.to_string());
            let primary = method.annotation(PRIMARY).is_some();
            found.push(Bean { name, primary, class: class.clone(), method: at });
        }
    }
    found
}

/// The name of a manager as two methods are compared: empty for the one used when none is named.
pub fn manager(program: &Program, name: &str) -> String {
    let primary = beans(program, MANAGER).into_iter().any(|bean| bean.primary && bean.name == name);
    if primary || name == "transactionManager" { String::new() } else { name.to_string() }
}

/// The propagation a `setPropagationBehavior` call sets; `None` when the value is not a constant.
fn set(flow: &MethodFlow, at: usize) -> Option<Propagation> {
    let value = flow.argument(at, 0)?;
    let source = *value.first()? as usize;
    if let Operand::Ldc(Const::Text(text)) = &flow.insn(source)?.operand {
        return Propagation::parse(text.strip_prefix("PROPAGATION_")?);
    }
    use Propagation::*;
    let by_number = [Required, Supports, Mandatory, RequiresNew, NotSupported, Never, Nested];
    by_number.get(usize::try_from(int_constant(flow, source)?).ok()?).copied()
}

/// The propagation a method gives the templates it sets up, the ones `own` accepts.
fn settings(flow: &MethodFlow, own: &dyn Fn(usize) -> bool) -> Option<Option<Propagation>> {
    let mut found = None;
    for at in 0..flow.len() {
        let setter = flow.call(at).is_some_and(|call| SETTERS.contains(&&*call.name));
        if setter && own(at) {
            found = Some(set(flow, at));
        }
    }
    found
}

fn of_bean(program: &Program, bean: &Bean) -> Option<Propagation> {
    let flow = program.flow(&bean.class, bean.method);
    if !flow.analyzed() {
        return None;
    }
    settings(&flow, &|_| true).unwrap_or(Some(Propagation::Required))
}

fn qualifier(annotations: &[crate::java::bytecode::annotations::Annotation]) -> Option<String> {
    let found = annotations.iter().find(|annotation| &*annotation.desc == QUALIFIER)?;
    annotations::strings(Some(found), "value").into_iter().next()
}

/// The qualifier written on the constructor parameter that fills the field.
fn parameter_qualifier(method: &Method, parameter: usize) -> Option<String> {
    let lists = &method.visible_parameter_annotations;
    let shift = descriptor::arguments(&method.desc).len().checked_sub(lists.len())?;
    qualifier(lists.get(parameter.checked_sub(shift)?)?)
}

fn injected(program: &Program, named: Option<String>, field: &str) -> Option<Propagation> {
    let found = beans(program, OPERATIONS);
    if found.is_empty() {
        return named.is_none().then_some(Propagation::Required);
    }
    let wanted = named.as_deref().unwrap_or(field);
    let chosen = found.iter().find(|bean| bean.name == wanted);
    let chosen = match named {
        Some(_) => chosen,
        None => chosen
            .or_else(|| found.iter().find(|bean| bean.primary))
            .or_else(|| found.first().filter(|_| found.len() == 1)),
    };
    of_bean(program, chosen?)
}

/// What the template in a field of the class does, by how the field is filled.
fn of_field(program: &Program, class: &Arc<Loaded>, name: &str) -> Option<Propagation> {
    let bodies: Vec<_> = (0..class.class.methods.len()).map(|at| program.flow(class, at)).collect();
    let mut made = false;
    let mut named = class
        .class
        .fields
        .iter()
        .find(|field| &*field.name == name)
        .and_then(|field| qualifier(&field.visible_annotations));
    for flow in bodies.iter().filter(|flow| flow.analyzed()) {
        let origins = Origins::new(flow);
        for at in 0..flow.len() {
            if !flow.is(at, PUTFIELD) || flow.field(at).is_none_or(|field| &*field.name != name) {
                continue;
            }
            let identity = origins.identity(flow.operands(at).last().copied());
            made |= identity.terminals.items().iter().any(|source| flow.insn(*source as usize).is_some());
            for slot in identity.parameters.items() {
                let count = descriptor::argument_count(&flow.def().desc);
                let parameter = (0..count).find(|parameter| flow.parameter_slot(*parameter) == *slot);
                named = named.or_else(|| parameter.and_then(|one| parameter_qualifier(flow.def(), one)));
            }
        }
    }
    if !made {
        return injected(program, named, name);
    }
    let mut found = Propagation::Required;
    for flow in bodies.iter().filter(|flow| flow.analyzed()) {
        let own = |at: usize| {
            let receiver = Origins::new(flow).identity(flow.receiver(at));
            receiver.terminals.items().iter().any(|source| {
                let source = *source as usize;
                flow.is(source, GETFIELD) && flow.field(source).is_some_and(|field| &*field.name == name)
            })
        };
        if let Some(set) = settings(flow, &own) {
            found = set?;
        }
    }
    Some(found)
}

/// The propagation of the template a call is made on; `None` when the code does not show it.
pub fn template(program: &Program, flow: &MethodFlow, at: usize) -> Option<Propagation> {
    let identity = Origins::new(flow).identity(flow.receiver(at));
    for source in identity.terminals.items() {
        let source = *source as usize;
        if let Some(field) = flow.field(source).filter(|_| flow.is(source, GETFIELD)) {
            return of_field(program, program.index.node(&field.owner)?, &field.name);
        }
    }
    let count = descriptor::argument_count(&flow.def().desc);
    let slot = *identity.parameters.items().first()?;
    let parameter = (0..count).find(|parameter| flow.parameter_slot(*parameter) == slot)?;
    let name = flow.local_name(slot, 0).unwrap_or_default().to_string();
    injected(program, parameter_qualifier(flow.def(), parameter), &name)
}
