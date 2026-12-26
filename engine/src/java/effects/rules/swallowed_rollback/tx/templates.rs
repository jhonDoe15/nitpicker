//! The `TransactionTemplate` a call is made on: its propagation and its manager, by how the template is made or
//! which bean Spring injects. A template the code does not show is `None`.
use super::attributes::Propagation;
use super::managers::{self, Bean, Manager, Managers, parameter, parameter_qualifier, qualifier};
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::{ARETURN, GETFIELD, INVOKESPECIAL, NEW, PUTFIELD};
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::Const;
use crate::java::effects::classes::store::Loaded;
use crate::java::effects::flow::fixed::int_constant;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::Program;
use std::rc::Rc;
use std::sync::Arc;

pub const OPERATIONS: &str = "org/springframework/transaction/support/TransactionOperations";
const TEMPLATE: &str = "org/springframework/transaction/support/TransactionTemplate";
const SETTERS: &[&str] = &["setPropagationBehavior", "setPropagationBehaviorName"];

#[derive(Clone)]
pub struct Template {
    pub propagation: Propagation,
    pub manager: Manager,
}

/// The propagation a setter gives; `None` when the value is not a constant.
fn set(flow: &MethodFlow, at: usize) -> Option<Propagation> {
    let [source] = Origins::new(flow)
        .identity(flow.argument(at, 0))
        .terminals
        .items()
        .to_vec()[..]
    else {
        return None;
    };
    if let Operand::Ldc(Const::Text(text)) = &flow.insn(source as usize)?.operand {
        return Propagation::parse(text.strip_prefix("PROPAGATION_")?);
    }
    use Propagation::{Mandatory, Nested, Never, NotSupported, Required, RequiresNew, Supports};
    let by_number = [Required, Supports, Mandatory, RequiresNew, NotSupported, Never, Nested];
    by_number
        .get(usize::try_from(int_constant(flow, source as usize)?).ok()?)
        .copied()
}

/// Applies the setters called on the objects `own` accepts.
fn settle(flow: &MethodFlow, own: &dyn Fn(&[u32]) -> bool, mut found: Template) -> Option<Template> {
    for at in 0..flow.len() {
        let Some(call) = flow.call(at).filter(|call| call.name.starts_with("set")) else {
            continue;
        };
        if !own(Origins::new(flow).identity(flow.receiver(at)).terminals.items()) {
            continue;
        }
        if SETTERS.contains(&&*call.name) {
            found.propagation = set(flow, at)?;
        } else if &*call.name == "setTransactionManager" {
            found.manager = Manager::Unknown;
        }
    }
    Some(found)
}

pub struct Templates<'a> {
    program: &'a Program,
    managers: Rc<Managers>,
    beans: Vec<Bean>,
}

impl<'a> Templates<'a> {
    pub fn new(program: &'a Program, managers: Rc<Managers>) -> Templates<'a> {
        Templates {
            program,
            managers,
            beans: managers::beans(program, OPERATIONS),
        }
    }

    /// The template a `new` node of the method makes and sets up.
    fn made(&self, flow: &MethodFlow, at: usize) -> Option<Template> {
        let new = matches!(flow.insn(at).map(|insn| &insn.operand), Some(Operand::Type(kind)) if &**kind == TEMPLATE);
        if !new || !flow.is(at, NEW) {
            return None;
        }
        let own = |sources: &[u32]| sources.contains(&(at as u32));
        let origins = Origins::new(flow);
        let init = (at..flow.len()).find(|index| {
            flow.is(*index, INVOKESPECIAL) && own(origins.identity(flow.receiver(*index)).terminals.items())
        })?;
        let manager = match descriptor::arguments(&flow.call(init)?.desc).as_slice() {
            [one] if descriptor::object_name(one) == Some(managers::MANAGER) => {
                self.managers.of_value(self.program, flow, flow.argument(init, 0))
            }
            [] if self.managers.single() => self.managers.usual(),
            _ => return None,
        };
        settle(
            flow,
            &own,
            Template {
                propagation: Propagation::Required,
                manager,
            },
        )
    }

    /// The template a method gives back, when it is one it makes.
    fn returned(&self, class: &Arc<Loaded>, method: usize) -> Option<Template> {
        let flow = self.program.flow(class, method);
        let mut returns = (0..flow.len()).filter(|at| flow.is(*at, ARETURN));
        let (Some(only), None) = (returns.next(), returns.next()) else {
            return None;
        };
        match Origins::new(&flow).identity(flow.top(only)).terminals.items() {
            [source] => self.made(&flow, *source as usize),
            _ => None,
        }
    }

    fn injected(&self, named: Option<String>, name: &str) -> Option<Template> {
        if self.beans.is_empty() {
            let usual = Template {
                propagation: Propagation::Required,
                manager: self.managers.usual(),
            };
            return named.is_none().then_some(usual);
        }
        let wanted = named.as_deref().unwrap_or(name);
        let by_name = self.beans.iter().find(|bean| bean.is(wanted));
        let chosen = match named {
            Some(_) => by_name,
            None => (self.beans.iter().find(|bean| bean.primary))
                .or(by_name)
                .or_else(|| self.beans.first().filter(|_| self.beans.len() == 1)),
        };
        chosen.and_then(|bean| self.returned(&bean.class, bean.method))
    }

    /// The template in a field of the class, by how the field is filled.
    fn of_field(&self, class: &Arc<Loaded>, name: &str) -> Option<Template> {
        let declared = class.class.fields.iter().find(|field| &*field.name == name)?;
        let bodies: Vec<_> = (0..class.class.methods.len())
            .map(|at| self.program.flow(class, at))
            .collect();
        let bodies: Vec<_> = bodies.into_iter().filter(|flow| flow.analyzed()).collect();
        let mut found: Option<Template> = None;
        for flow in &bodies {
            for at in (0..flow.len()).filter(|at| flow.is(*at, PUTFIELD)) {
                if flow.field(at).is_none_or(|field| &*field.name != name) {
                    continue;
                }
                let value = flow.operands(at).last().copied();
                let copied = |source: &u32| flow.field(*source as usize).is_some();
                if found.is_some() || Origins::new(flow).identity(value).terminals.items().iter().any(copied) {
                    return None;
                }
                let stored = self.of_value(flow, value)?;
                found = Some(stored);
            }
        }
        let found = match found {
            Some(found) => found,
            None => self.injected(qualifier(&declared.visible_annotations), name)?,
        };
        bodies.iter().try_fold(found, |found, flow| {
            let own = |sources: &[u32]| {
                let reads = |at: usize| flow.is(at, GETFIELD) && flow.field(at).is_some_and(|one| &*one.name == name);
                sources.iter().any(|source| reads(*source as usize))
            };
            settle(flow, &own, found)
        })
    }

    fn of_value(&self, flow: &MethodFlow, value: Option<Sources<'_>>) -> Option<Template> {
        let identity = Origins::new(flow).identity(value);
        let source = match (identity.terminals.items(), identity.parameters.items()) {
            ([source], []) => *source as usize,
            ([], [slot]) => {
                let (position, name) = parameter(flow, *slot)?;
                return self.injected(parameter_qualifier(flow.def(), position), &name);
            }
            _ => return None,
        };
        if let Some(field) = flow.field(source) {
            return self.of_field(self.program.index.node(&field.owner)?, &field.name);
        }
        if let Some(call) = flow.call(source) {
            let (owner, method) = self.program.declaration(&call.owner, &call.name, &call.desc)?;
            return self.returned(&owner, method);
        }
        self.made(flow, source)
    }

    /// The template the call at the node is made on.
    pub fn called(&self, flow: &MethodFlow, at: usize) -> Option<Template> {
        self.of_value(flow, flow.receiver(at))
    }
}
