//! The transaction managers of the application: which one an annotation, a template or a repository uses.
use crate::java::bytecode::annotations::Annotation;
use crate::java::bytecode::class::Method;
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::GETFIELD;
use crate::java::bytecode::descriptor::{self, object_name};
use crate::java::effects::classes::annotations::{self, Annotated};
use crate::java::effects::classes::store::Loaded;
use crate::java::effects::flow::fixed::int_constant;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::Program;
use std::rc::Rc;
use std::sync::Arc;

const BEAN: &str = "Lorg/springframework/context/annotation/Bean;";
const PRIMARY: &str = "Lorg/springframework/context/annotation/Primary;";
const QUALIFIER: &str = "Lorg/springframework/beans/factory/annotation/Qualifier;";
const STEREOTYPES: &str = "Lorg/springframework/stereotype/";
const STEREOTYPE: &str = "Lorg/springframework/stereotype/Component;";
const REPOSITORIES: &str = "Lorg/springframework/data/jpa/repository/config/EnableJpaRepositories;";
pub const MANAGER: &str = "org/springframework/transaction/PlatformTransactionManager";
/// The name of the manager Spring takes when none is named.
const USUAL: &str = "transactionManager";
const MARKS_JOINED: &str = "setGlobalRollbackOnParticipationFailure";

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Manager {
    /// The one used when none is named.
    Usual,
    Named(String),
    Unknown,
}

impl Manager {
    pub fn same(&self, other: &Manager) -> bool {
        self == other && *self != Manager::Unknown
    }
}

pub struct Bean {
    pub names: Vec<String>,
    pub primary: bool,
    pub class: Arc<Loaded>,
    pub method: usize,
}

/// The `@Bean` methods that make something of the kind.
pub fn beans(program: &Program, kind: &str) -> Vec<Bean> {
    let mut found = Vec::new();
    for class in program.index.project_classes() {
        for (at, method) in class.class.methods.iter().enumerate() {
            let Some(bean) = method.annotation(BEAN) else { continue };
            let makes = object_name(descriptor::returns(&method.desc));
            if !makes.is_some_and(|made| program.index.is_subtype(made, kind)) {
                continue;
            }
            let written = |name: &str| annotations::strings(Some(bean), name);
            let mut names: Vec<String> = written("value").into_iter().chain(written("name")).collect();
            if names.is_empty() {
                names.push(method.name.to_string());
            }
            let primary = method.annotation(PRIMARY).is_some();
            found.push(Bean {
                names,
                primary,
                class: class.clone(),
                method: at,
            });
        }
    }
    found
}

pub fn qualifier(annotations: &[Annotation]) -> Option<String> {
    let found = annotations.iter().find(|annotation| &*annotation.desc == QUALIFIER)?;
    annotations::strings(Some(found), "value").into_iter().next()
}

/// The qualifier written on a parameter of the method.
pub fn parameter_qualifier(method: &Method, parameter: usize) -> Option<String> {
    let lists = &method.visible_parameter_annotations;
    let shift = descriptor::arguments(&method.desc).len().checked_sub(lists.len())?;
    qualifier(lists.get(parameter.checked_sub(shift)?)?)
}

/// The position and the name of the parameter in the slot.
pub fn parameter(flow: &MethodFlow, slot: u32) -> Option<(usize, String)> {
    let count = descriptor::argument_count(&flow.def().desc);
    let position = (0..count).find(|parameter| flow.parameter_slot(*parameter) == slot)?;
    Some((position, flow.local_name(slot, 0).unwrap_or_default().to_string()))
}

/// The repositories of some packages and the manager their configuration names.
struct Area {
    packages: Vec<String>,
    manager: Manager,
}

pub struct Managers {
    beans: Vec<Bean>,
    areas: Vec<Area>,
    /// Whether some manager does not mark a transaction for the failure of a call that joined it.
    lenient: bool,
}

fn package(class: &str) -> String {
    class.rfind('/').map_or("", |slash| &class[..slash]).replace('/', ".")
}

impl Bean {
    pub fn is(&self, name: &str) -> bool {
        self.names.iter().any(|one| one == name)
    }
}

/// Whether some method turns off the mark that a failure leaves on a transaction it only joined.
fn lenient(program: &Program) -> bool {
    let mut setting = Vec::new();
    let classes = program.index.project_classes().iter();
    for class in classes.filter(|class| class.named().calls_any(&[MARKS_JOINED])) {
        for (at, method) in class.class.methods.iter().enumerate() {
            let nodes = method
                .code
                .iter()
                .flat_map(|code| code.nodes.iter())
                .filter_map(|node| node.insn());
            let set = |operand: &Operand| matches!(operand, Operand::Method(call) if &*call.name == MARKS_JOINED);
            if nodes.map(|insn| &insn.operand).any(set) {
                setting.push(program.flow(class, at));
            }
        }
    }
    let on = |flow: &MethodFlow, at: usize| {
        let given = Origins::new(flow).identity(flow.argument(at, 0));
        matches!(given.terminals.items(), [one] if int_constant(flow, *one as usize) == Some(1))
    };
    let off = |flow: &Rc<MethodFlow>| (0..flow.len()).any(|at| flow.calls_one_of(at, &[MARKS_JOINED]) && !on(flow, at));
    setting.iter().any(off)
}

impl Managers {
    pub fn of(program: &Program) -> Managers {
        let lenient = lenient(program);
        let mut managers = Managers {
            beans: beans(program, MANAGER),
            areas: Vec::new(),
            lenient,
        };
        for node in program.index.project_classes() {
            let Some(found) = node.class.annotation(REPOSITORIES) else {
                continue;
            };
            let texts = |name: &str| annotations::strings(Some(found), name);
            let mut packages: Vec<String> = texts("basePackages").into_iter().chain(texts("value")).collect();
            packages.extend(texts("basePackageClasses").iter().map(|class| package(class)));
            if packages.is_empty() {
                packages.push(package(&node.class.name));
            }
            let named = texts("transactionManagerRef").into_iter().next().unwrap_or_default();
            let manager = managers.named(&named);
            managers.areas.push(Area { packages, manager });
        }
        managers
    }

    pub fn single(&self) -> bool {
        self.beans.len() < 2
    }

    pub fn usual(&self) -> Manager {
        self.named("")
    }

    /// The manager of this name, as an annotation gives it.
    pub fn named(&self, name: &str) -> Manager {
        if self.lenient {
            return Manager::Unknown;
        }
        let usual = self.beans.iter().find(|bean| bean.primary || self.beans.len() == 1);
        let same = usual.map_or(name == USUAL, |bean| bean.is(name));
        if name.is_empty() || same {
            Manager::Usual
        } else {
            Manager::Named(name.to_string())
        }
    }

    /// The manager the configuration gives a repository without an annotation that names one.
    pub fn of_repository(&self, repository: &str) -> Manager {
        let own = format!("{}.", package(repository));
        let inside = |one: &String| one.contains(['$', '#', '*']) || own.starts_with(&format!("{one}."));
        let mut found = self
            .areas
            .iter()
            .filter(|area| area.packages.iter().any(inside))
            .map(|area| &area.manager);
        let first = found.next().unwrap_or(&Manager::Usual);
        if found.all(|other| other == first) {
            first.clone()
        } else {
            Manager::Unknown
        }
    }

    /// The manager Spring gives a parameter or field of a bean.
    pub fn injected(&self, qualifier: Option<String>, name: &str) -> Manager {
        if let Some(named) = qualifier {
            return self.named(&named);
        }
        if self.single() || self.beans.iter().any(|bean| bean.primary) {
            return self.usual();
        }
        if self.beans.iter().any(|bean| bean.is(name)) {
            self.named(name)
        } else {
            Manager::Unknown
        }
    }

    /// The manager a value is, where the method has it from a parameter or a field.
    pub fn of_value(&self, program: &Program, flow: &MethodFlow, value: Option<Sources<'_>>) -> Manager {
        let identity = Origins::new(flow).identity(value);
        match (identity.terminals.items(), identity.parameters.items()) {
            ([], [slot]) => {
                let Some((position, name)) = parameter(flow, *slot) else {
                    return Manager::Unknown;
                };
                let qualifier = parameter_qualifier(flow.def(), position);
                let filled = flow.def().annotation(BEAN).is_some()
                    || (&*flow.def().name == "<init>" && self::bean(program, &flow.owner));
                if filled || qualifier.is_some() || self.single() {
                    return self.injected(qualifier, &name);
                }
                Manager::Unknown
            }
            ([source], []) => {
                let source = *source as usize;
                if let Some(call) = flow.call(source) {
                    let made = self
                        .beans
                        .iter()
                        .find(|bean| bean.class.method(bean.method).name == call.name);
                    return made.map_or(Manager::Unknown, |bean| self.named(&bean.names[0]));
                }
                let read = flow.field(source).filter(|_| flow.is(source, GETFIELD));
                let node = read.and_then(|field| Some((field, program.index.node(&field.owner)?)));
                let Some((field, node)) = node else {
                    return Manager::Unknown;
                };
                let declared = node.class.fields.iter().find(|one| one.name == field.name);
                let qualifier = declared.and_then(|one| qualifier(&one.visible_annotations));
                if qualifier.is_some() || self.single() {
                    return self.injected(qualifier, &field.name);
                }
                Manager::Unknown
            }
            _ => Manager::Unknown,
        }
    }
}

/// Whether Spring makes the objects of the class, so that it chooses what their constructor gets.
fn bean(program: &Program, class: &Loaded) -> bool {
    let carries = |desc: &str| program.index.annotated(annotations::internal_name(desc), STEREOTYPE);
    class
        .class
        .annotations()
        .any(|one| one.desc.starts_with(STEREOTYPES) || carries(&one.desc))
}
