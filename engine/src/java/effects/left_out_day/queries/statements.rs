use super::super::columns::Column;
use super::super::eval::names::left_out;
use super::super::exprs::{Expr, Id, UNKNOWN};
use super::text::derived;
use super::text::written::{Compared, Table, clean, compared, tables};
use super::{Bound, Limit, Queries};
use crate::java::bytecode::annotations::{Annotation, Element};
use crate::java::bytecode::class::Method;
use crate::java::bytecode::descriptor::{self, object_name};
use crate::java::bytecode::pool::Member;
use crate::java::effects::classes::annotations::{self, Annotated};
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::lost_update::data::statements::numbered;
use crate::java::effects::stale::bulk::{NATIVE_QUERY, QUERY};
use std::rc::Rc;
use std::sync::Arc;

const SQL_QUERIES: &[&str] = &[
    NATIVE_QUERY,
    "Lorg/springframework/data/jdbc/repository/query/Query;",
    "Lorg/springframework/data/r2dbc/repository/Query;",
];
const MYBATIS: &[&str] = &[
    "Lorg/apache/ibatis/annotations/Select;",
    "Lorg/apache/ibatis/annotations/Delete;",
];
const MONGO: &str = "org/springframework/data/mongodb/repository/";
const JDBC: &str = "org/springframework/jdbc/core/JdbcOperations";
const JDBC_TEMPLATE: &str = "org/springframework/jdbc/core/JdbcTemplate";
const PAGES: &[&str] = &[
    "org/springframework/data/domain/Pageable",
    "org/springframework/data/domain/Sort",
];

pub struct Text<'t> {
    pub text: &'t str,
    pub sql: bool,
    pub class: Option<Arc<str>>,
}

#[derive(Clone)]
pub struct Asked {
    pub column: Column,
    pub bound: Bound,
    pub name: String,
    pub group: usize,
}

fn text_of(query: &Annotation) -> String {
    annotations::strings(Some(query), "value").join(" ")
}

fn position(method: &Method, name: &str) -> Option<usize> {
    if let Some(number) = name.strip_prefix('?') {
        return number.parse::<usize>().ok()?.checked_sub(1);
    }
    let lists = [
        &method.visible_parameter_annotations,
        &method.invisible_parameter_annotations,
    ];
    let named = |at: usize| {
        let mut own = lists.iter().filter_map(|list| list.get(at)).flatten();
        let written = annotations::strings(own.find(|one| one.desc.ends_with("/Param;")), "value").pop();
        written.or_else(|| {
            method
                .parameters
                .get(at)
                .and_then(|(name, _)| name.as_ref().map(ToString::to_string))
        })
    };
    (0..descriptor::argument_count(&method.desc)).find(|at| named(*at).as_deref() == name.strip_prefix(':'))
}

impl Queries<'_> {
    pub fn of_a_call(&self, flow: &Rc<MethodFlow>, index: usize, member: &Member) -> Vec<Limit> {
        let index_of = &self.eval.program.index;
        if self.eval.program.kinds.is_repository(&member.owner) {
            return self.of_a_repository(flow, index, member).unwrap_or_default();
        }
        if [JDBC, JDBC_TEMPLATE]
            .iter()
            .any(|kind| index_of.is_subtype(&member.owner, kind))
        {
            return self.of_plain_sql(flow, index);
        }
        let Some((owner, method)) = self.eval.program.declaration(&member.owner, &member.name, &member.desc) else {
            return Vec::new();
        };
        let method = owner.method(method);
        let Some(query) = method.any_annotation(MYBATIS) else {
            return Vec::new();
        };
        let text = text_of(query);
        self.of_a_method(
            flow,
            index,
            method,
            &Text {
                text: &text,
                sql: true,
                class: None,
            },
        )
    }

    fn of_a_repository(&self, flow: &Rc<MethodFlow>, index: usize, member: &Member) -> Option<Vec<Limit>> {
        let program = self.eval.program;
        let entity: Arc<str> = Arc::from(self.repositories.entity(&member.owner)?);
        let (owner, method) = program.declaration(&member.owner, &member.name, &member.desc)?;
        let method = owner.method(method);
        if let Some(query) = method.annotations().find(|one| one.desc.ends_with("Query;")) {
            let native = annotations::value(Some(query), "nativeQuery") == Some(&Element::Boolean(true));
            let sql = native || SQL_QUERIES.contains(&&*query.desc);
            if !sql && &*query.desc != QUERY {
                return None;
            }
            let text = text_of(query).replace("#{#entityName}", super::super::columns::simple(&entity));
            return Some(self.of_a_method(
                flow,
                index,
                method,
                &Text {
                    text: &text,
                    sql,
                    class: Some(entity),
                },
            ));
        }
        let mongo = program
            .index
            .ancestors(&member.owner)
            .order
            .iter()
            .any(|name| name.starts_with(MONGO));
        let mut found = Vec::new();
        for (group, parts) in derived::parts(&member.name, mongo).into_iter().enumerate() {
            if group > 0 && !found.is_empty() {
                break;
            }
            for part in parts {
                let Some(column) = self.names.camel(self.eval, &entity, part.property) else {
                    continue;
                };
                let value = self.argument(flow, index, method, part.position);
                found.push(Limit {
                    column,
                    bound: part.bound,
                    value,
                    index,
                    group: 0,
                });
            }
        }
        Some(found)
    }

    fn argument(&self, flow: &Rc<MethodFlow>, index: usize, method: &Method, position: usize) -> Id {
        let value = flow
            .argument(index, position)
            .map_or(UNKNOWN, |sources| self.eval.value(flow, sources));
        let name = method.parameters.get(position).and_then(|(name, _)| name.as_deref());
        if name.is_some_and(left_out) {
            self.eval.exprs.add(Expr::LeftOut(value))
        } else {
            value
        }
    }

    fn of_a_method(&self, flow: &Rc<MethodFlow>, index: usize, method: &Method, text: &Text) -> Vec<Limit> {
        let limits = self.of_a_text(text);
        let mut named: Vec<&str> = Vec::new();
        limits.iter().for_each(|one| {
            if !named.contains(&one.name.as_str()) {
                named.push(&one.name);
            }
        });
        let kinds = descriptor::arguments(&method.desc);
        let given: Vec<usize> = (0..kinds.len())
            .filter(|at| object_name(kinds[*at]).is_none_or(|kind| !PAGES.contains(&kind)))
            .collect();
        let nameless = method.parameters.is_empty() && method.visible_parameter_annotations.is_empty();
        let bind = |name: &str| {
            let in_order = || given.get(named.iter().position(|one| *one == name)?).copied();
            let alone = nameless && given.len() == named.len();
            let first = name.split('.').next().unwrap_or(name);
            let at = position(method, first).or_else(|| in_order().filter(|_| alone))?;
            let value = self.argument(flow, index, method, at);
            Some(
                name.split('.')
                    .skip(1)
                    .fold(value, |of, field| self.eval.read(of, kinds.get(at).copied(), field)),
            )
        };
        let limit = |one: Asked| {
            let value = self.open(&one.name, bind(&one.name)?);
            Some(Limit {
                column: one.column,
                bound: one.bound,
                value,
                index,
                group: one.group,
            })
        };
        limits.iter().cloned().filter_map(limit).collect()
    }

    pub fn open(&self, name: &str, value: Id) -> Id {
        if left_out(name) {
            self.eval.exprs.add(Expr::LeftOut(value))
        } else {
            value
        }
    }

    pub fn of_a_text(&self, text: &Text) -> Vec<Asked> {
        let words = clean(&numbered(text.text));
        let tables = tables(&words);
        let one = |one: Compared| {
            let column = self.column(text, &tables, &one.column)?;
            Some(Asked {
                column,
                bound: one.bound,
                name: one.parameter,
                group: one.group,
            })
        };
        compared(&words).into_iter().filter_map(one).collect()
    }

    fn class(&self, text: &Text, tables: &[Table], table: &Table) -> Option<Arc<str>> {
        let parts: Vec<&str> = table.name.split('.').collect();
        if let ([alias, name], false) = (&parts[..], text.sql)
            && let Some(outer) = tables.iter().find(|one| one.alias.as_deref() == Some(alias))
        {
            return self.names.inside(self.eval, &self.class(text, tables, outer)?, name);
        }
        let own = text
            .class
            .clone()
            .filter(|class| self.names.is_named(class, &table.name));
        own.or_else(|| self.names.table(self.eval, &table.name))
    }

    fn column(&self, text: &Text, tables: &[Table], written: &str) -> Option<Column> {
        let parts: Vec<&str> = written.split('.').collect();
        let named = |table: &&Table| {
            table.alias.as_deref() == Some(parts[0]) || parts.len() > 1 && table.name.eq_ignore_ascii_case(parts[0])
        };
        let own = tables.iter().find(named).filter(|_| parts.len() > 1);
        let path = if own.is_some() { &parts[1..] } else { &parts[..] };
        let of = |table: &Table| {
            let class = self.class(text, tables, table)?;
            if !text.sql {
                return self.names.path(self.eval, &class, path);
            }
            let name = path.last()?.trim_matches(['"', '`', '[', ']']);
            let shown = format!("{}.{name}", table.name);
            self.names
                .stored_as(self.eval, &class, name)
                .map(|column| Column { shown, ..column })
        };
        match own {
            Some(table) => of(table),
            None => tables.iter().find_map(of),
        }
    }

    fn of_plain_sql(&self, flow: &Rc<MethodFlow>, index: usize) -> Vec<Limit> {
        let of = self.eval.operands(flow, index);
        let Some(Expr::Text(text)) = of.get(1).map(|text| self.eval.exprs.get(*text)) else {
            return Vec::new();
        };
        let given = self.elements(flow, index);
        let limits = self
            .of_a_text(&Text {
                text: &text,
                sql: true,
                class: None,
            })
            .into_iter();
        let bind = |name: &str| {
            given
                .get(name.strip_prefix('?')?.parse::<usize>().ok()?.checked_sub(1)?)
                .copied()
        };
        let limit = |Asked {
                         column,
                         bound,
                         name,
                         group,
                     }| {
            Some(Limit {
                column,
                bound,
                value: bind(&name)?,
                index,
                group,
            })
        };
        limits.filter_map(limit).collect()
    }
}
