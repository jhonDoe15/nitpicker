use super::super::columns::Column;
use super::super::exprs::{Expr, Id};
use super::apart::Built;
use super::{Bound, Limit, Queries};
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::{Const, Member};
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::origins::Origins;
use regex::Regex;
use std::rc::Rc;
use std::sync::{Arc, LazyLock};

const DSL: &str = "com/querydsl/core/types/dsl/";
pub(super) const WRAPPERS: &str = "com/baomidou/mybatisplus/";
static ARGUMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<L([^;<>]+);>").expect("pattern"));

fn bounds(name: &str) -> &'static [Bound] {
    const CLOSED: Bound = Bound::Last { included: true };
    const OPEN: Bound = Bound::Last { included: false };
    match name {
        "between" => &[Bound::First, CLOSED],
        "greaterThan" | "greaterThanOrEqualTo" | "goe" | "gt" | "ge" | "after" => &[Bound::First],
        "lessThanOrEqualTo" | "loe" | "le" => &[CLOSED],
        "lessThan" | "lt" | "before" => &[OPEN],
        _ => &[],
    }
}

fn argument_of(signature: Option<&str>) -> Option<Arc<str>> {
    ARGUMENT.captures(signature?).map(|found| Arc::from(&found[1]))
}

fn getter(name: &str) -> Option<&str> {
    ["get", "is"]
        .iter()
        .find_map(|start| name.strip_prefix(start))
        .filter(|rest| !rest.is_empty())
}

impl Queries<'_> {
    pub fn built(&self, flow: &Rc<MethodFlow>) -> Vec<Limit> {
        let mut found = Vec::new();
        for index in 0..flow.len() {
            let Some(member) = flow.call(index) else { continue };
            let bounds = bounds(&member.name);
            if bounds.is_empty() {
                continue;
            }
            let Some((column, given, of)) = self.built_column(flow, index, member) else {
                continue;
            };
            for (bound, value) in bounds.iter().zip(given) {
                let limit = Limit {
                    column: column.clone(),
                    bound: *bound,
                    value,
                    index,
                    group: 0,
                };
                found.push(Built { limit, of });
            }
        }
        self.grouped(flow, found)
    }

    fn built_column(&self, flow: &Rc<MethodFlow>, index: usize, member: &Member) -> Option<(Column, Vec<Id>, usize)> {
        if member.owner.ends_with("CriteriaBuilder") {
            let of = self.eval.operands(flow, index);
            let (column, root) = self.criteria_path(flow, *of.get(1)?)?;
            return Some((column, of[2..].to_vec(), root.0 as usize));
        }
        if member.owner.starts_with(DSL) {
            let of = self.eval.operands(flow, index);
            return Some((self.dsl_path(*of.first()?)?, of[1..].to_vec(), 0));
        }
        if !member.owner.starts_with(WRAPPERS) {
            return None;
        }
        let optional = usize::from(descriptor::arguments(&member.desc).first() == Some(&"Z"));
        let of = self.eval.operands(flow, index);
        let column = self.wrapped_column(flow, index, optional, *of.get(1 + optional)?)?;
        Some((column, of[2 + optional..].to_vec(), Self::wrapper_of(flow, index)))
    }

    fn criteria_path(&self, flow: &Rc<MethodFlow>, path: Id) -> Option<(Column, Id)> {
        let exprs = &self.eval.exprs;
        let mut names = Vec::new();
        let mut at = path;
        let class = loop {
            match exprs.get(at) {
                Expr::Step { name, of } if ["get", "join", "fetch"].contains(&&*name) => {
                    let property = match exprs.get(*of.get(1)?) {
                        Expr::Text(text) => text,
                        Expr::Constant(name) => Arc::from(name.rsplit('.').next()?),
                        _ => return None,
                    };
                    names.push(property);
                    at = of[0];
                }
                Expr::Step { name, of } if &*name == "from" => match exprs.get(*of.get(1)?) {
                    Expr::Class(class) => break class,
                    _ => return None,
                },
                Expr::Parameter(slot) => break self.root_class(flow, slot)?,
                _ => return None,
            }
        };
        names.reverse();
        let path: Vec<&str> = names.iter().flat_map(|name| name.split('.')).collect();
        Some((self.names.path(self.eval, &class, &path)?, at))
    }

    fn root_class(&self, flow: &Rc<MethodFlow>, slot: u32) -> Option<Arc<str>> {
        let locals = flow.def().code.as_ref().map_or(&[][..], |code| &code.locals);
        let own = locals
            .iter()
            .find(|local| u32::from(local.index) == slot && local.signature.is_some());
        if let Some(class) = own.and_then(|local| argument_of(local.signature.as_deref())) {
            return Some(class);
        }
        self.eval.callers(flow).iter().find_map(|caller| {
            let made = argument_of(caller.flow.def().signature.as_deref().map(descriptor::returns));
            made.filter(|_| caller.flow.dynamic(caller.index).is_some())
        })
    }

    fn dsl_path(&self, path: Id) -> Option<Column> {
        let Expr::Field { class, name, .. } = self.eval.exprs.get(path) else {
            return None;
        };
        let entity = argument_of(self.eval.program.index.node(&class)?.class.signature.as_deref())?;
        self.names.property(self.eval, &entity, &name)
    }

    fn wrapped_column(&self, flow: &Rc<MethodFlow>, index: usize, optional: usize, column: Id) -> Option<Column> {
        if let Expr::Text(name) = self.eval.exprs.get(column) {
            let locals = flow.def().code.as_ref().map_or(&[][..], |code| &code.locals);
            let wrappers = locals
                .iter()
                .filter(|local| local.desc.starts_with("Lcom/baomidou/mybatisplus/"));
            let mut classes: Vec<_> = wrappers
                .filter_map(|local| argument_of(local.signature.as_deref()))
                .collect();
            classes.dedup();
            let [class] = &classes[..] else { return None };
            return self.names.stored_as(self.eval, class, &name);
        }
        let from = Origins::new(flow).identity(flow.argument(index, optional)).terminals;
        let [only] = from.items() else { return None };
        let Some(Const::Handle(handle)) = flow.dynamic(*only as usize)?.arguments.get(1) else {
            return None;
        };
        self.names
            .property(self.eval, &handle.member.owner, getter(&handle.member.name)?)
    }
}
