pub mod aspects;
pub mod locks;

use super::super::annotated::above;
use super::super::judge::Reason;
use super::super::judge::settings::Level;
use super::super::values::Value;
use super::{Context, Site, Walk};
use crate::java::bytecode::annotations::{Annotation, Element};
use crate::java::bytecode::class::ACC_STATIC;
use crate::java::bytecode::pool::Member;
use crate::java::effects::classes::annotations::{self, Annotated, internal_name};
use crate::java::effects::classes::index::{ACC_PRIVATE, ClassIndex};
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::scopes::TRANSACTIONAL;

const CONTAINERS: &[&str] = &["Stateless;", "Stateful;", "Singleton;", "MessageDriven;"];
const TEMPLATE: &str = "org/springframework/transaction/support/TransactionTemplate";
const DEFINITION: &str = "org/springframework/transaction/support/DefaultTransactionDefinition";
const DEEPEST: usize = 5;

pub struct Transaction {
    pub level: Level,
    pub read_only: bool,
    pub open: bool,
    pub name: String,
}

struct Declared {
    level: Level,
    propagation: String,
    read_only: bool,
    on_the_method: bool,
}

fn declared(annotation: &Annotation, on_the_method: bool) -> Declared {
    let named = |key: &str| annotations::enum_value(Some(annotation), key);
    let text = |key: &str| {
        annotations::strings(Some(annotation), key)
            .iter()
            .any(|text| !text.is_empty())
    };
    let manager = text("value") || text("transactionManager");
    let level = if manager {
        Level::Unknown
    } else {
        named("isolation").map_or(Level::Default, Level::named)
    };
    Declared {
        level,
        propagation: named("propagation")
            .or_else(|| named("value"))
            .unwrap_or("REQUIRED")
            .to_string(),
        read_only: annotations::value(Some(annotation), "readOnly") == Some(&Element::Boolean(true)),
        on_the_method,
    }
}

enum Found {
    Nothing,
    Unclear,
    Declared(Declared),
}

fn of_annotation(index: &ClassIndex, one: &Annotation, on_the_method: bool, deep: usize) -> Found {
    if TRANSACTIONAL.contains(&&*one.desc) {
        return Found::Declared(declared(one, on_the_method));
    }
    let name = internal_name(&one.desc);
    if index.library(name).is_none() {
        let name = one.desc.to_ascii_lowercase();
        return if name.contains("transact") {
            Found::Unclear
        } else {
            Found::Nothing
        };
    }
    if one.desc.contains("/ejb/") && CONTAINERS.iter().any(|end| one.desc.ends_with(end)) {
        return Found::Unclear;
    }
    let around = above(index, name).into_iter().filter(|_| deep < DEEPEST);
    let found = around.map(|outer| of_annotation(index, &outer, on_the_method, deep + 1));
    match found.into_iter().find(|found| !matches!(found, Found::Nothing)) {
        Some(Found::Declared(found)) if !one.values.is_empty() => Found::Declared(Declared {
            level: Level::Unknown,
            ..found
        }),
        found => found.unwrap_or(Found::Nothing),
    }
}

impl Walk<'_> {
    fn declaration_of(&self, flow: &MethodFlow) -> Found {
        let index = &self.program().index;
        let own = flow.def().annotations().map(|one| of_annotation(index, one, true, 0));
        let class = flow.owner_name();
        let ancestors = index.ancestors(class);
        let of_class = |name: &str| {
            let header = index.header(name);
            let class = header.class()?;
            class
                .annotations()
                .map(|one| of_annotation(index, one, false, 0))
                .find(|one| !matches!(one, Found::Nothing))
        };
        let on_the_method = own.into_iter().find(|one| !matches!(one, Found::Nothing));
        let around = || {
            let inherited = ancestors
                .order
                .iter()
                .map(|name| &**name)
                .filter(|name| !name.starts_with("java/"));
            std::iter::once(class).chain(inherited).find_map(of_class)
        };
        on_the_method.or_else(around).unwrap_or(Found::Nothing)
    }

    pub fn transactional(&mut self, flow: &MethodFlow, proxied: bool) -> Option<usize> {
        let made = flow.def().name.contains("lambda$") || self.program().anonymous(flow.owner_name());
        if made || flow.def().name.starts_with('<') || flow.def().access & ACC_STATIC != 0 {
            return None;
        }
        let found = self.declaration_of(flow);
        let open = proxied && flow.def().access & ACC_PRIVATE == 0;
        match found {
            Found::Nothing => {
                self.context.hidden |= self.world.settings.advised && open;
                None
            }
            Found::Unclear => {
                self.context.hidden = true;
                None
            }
            Found::Declared(declared) if open => self.open(&declared, flow.name()),
            Found::Declared(declared) => {
                if declared.on_the_method {
                    self.context.ignored = Some(Reason::OwnCall(declared.level));
                }
                None
            }
        }
    }

    fn open(&mut self, declared: &Declared, name: &str) -> Option<usize> {
        let current = self.context.transaction;
        let fresh = match (declared.propagation.as_str(), current) {
            ("REQUIRES_NEW", _) | ("REQUIRED" | "NESTED", None) => true,
            ("REQUIRED" | "NESTED" | "SUPPORTS" | "MANDATORY", Some(outer)) => {
                let outer = &self.transactions[outer];
                if declared.level != outer.level && declared.level != Level::Default {
                    self.context.ignored = Some(Reason::Joined(declared.level, outer.name.clone()));
                }
                false
            }
            ("SUPPORTS", None) => false,
            ("NOT_SUPPORTED", _) | ("NEVER", None) => {
                self.context.transaction = None;
                false
            }
            _ => {
                self.context.hidden = true;
                false
            }
        };
        fresh.then(|| self.begin(declared.level, declared.read_only, name))
    }

    fn begin(&mut self, level: Level, read_only: bool, name: &str) -> usize {
        self.transactions.push(Transaction {
            level,
            read_only,
            open: true,
            name: name.to_string(),
        });
        let number = self.transactions.len() - 1;
        self.context.transaction = Some(number);
        self.context.ignored = None;
        number
    }

    pub fn close(&mut self, number: usize) {
        self.context.transaction = Some(number);
        if !self.transactions[number].read_only {
            self.commit(number);
        }
        self.transactions[number].open = false;
    }

    pub fn defined(&mut self, member: &Member, arguments: &[Value]) {
        let Some((this, given)) = arguments.split_first() else {
            return;
        };
        if given.is_empty() || !self.owner(member).defines {
            return;
        }
        let level = if member.desc.contains("/TransactionDefinition;") {
            let plain = |class: std::sync::Arc<str>| &*class == DEFINITION;
            let of = given.last().unwrap_or(&Value::Unknown);
            let unset = if self.class_made(of).is_some_and(plain) {
                Level::Default
            } else {
                Level::Unknown
            };
            self.templates.get(of).copied().unwrap_or(unset)
        } else if &*member.owner == TEMPLATE {
            return;
        } else {
            Level::Unknown
        };
        self.templates.insert(this.clone(), level);
    }

    pub fn template(&mut self, at: Site, member: &Member, arguments: &[Value]) -> Option<Value> {
        let this = arguments.first()?;
        let owner = self.owner(member);
        if owner.defines && member.name.starts_with("set") {
            let level = match (&*member.name, arguments.get(1)) {
                ("setIsolationLevel", Some(Value::Int(number))) => Level::numbered(*number),
                ("setTimeout" | "setName", _) => return Some(Value::Unknown),
                _ => Level::Unknown,
            };
            self.templates.insert(this.clone(), level);
            return Some(Value::Unknown);
        }
        if !owner.runs || !member.name.starts_with("execute") {
            return None;
        }
        let made = self.class_made(this).is_some();
        let unset = if self.world.levels_in_code && !made {
            Level::Unknown
        } else {
            Level::Default
        };
        let level = self.templates.get(this).copied().unwrap_or(unset);
        let before: Context = self.context.clone();
        let name = self.frames[at.frame].flow.name().to_string();
        let opened = match (before.transaction, level) {
            (Some(_), Level::Unknown) => {
                self.context.hidden = true;
                None
            }
            (Some(_), _) => None,
            (None, _) => Some(self.begin(level, false, &name)),
        };
        let value = self.apply(at, arguments.get(1)?, &[Value::Unknown]);
        if let Some(opened) = opened {
            self.close(opened);
        }
        self.context = before;
        Some(value)
    }
}
