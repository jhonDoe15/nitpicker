use super::super::values::{Value, names};
use super::super::walk::owners::Data;
use super::super::walk::{Function, Site, Walk};
use super::{Library, Lock, Query, Source, entities};
use crate::java::bytecode::class::Method;
use crate::java::bytecode::descriptor::{self, object_name, returns};
use crate::java::bytecode::pool::Member;
use crate::java::effects::classes::annotations::{self, Annotated, find};
use regex::Regex;
use std::sync::LazyLock;

const SELECT: &str = "Lorg/apache/ibatis/annotations/Select;";
const UPDATE: &str = "Lorg/apache/ibatis/annotations/Update;";
const PARAM: &str = "Lorg/apache/ibatis/annotations/Param;";
const WRAPPERS: &str = "com/baomidou/mybatisplus/core/conditions/";
const LIMITS: &[&str] = &["gt", "ge", "lt", "le", "ne"];
const HARMLESS: &[&str] = &["select", "orderByAsc", "orderByDesc", "orderBy", "lambda"];
static ENTITY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:BaseMapper<|IService<|ServiceImpl<L[^;]+;)L([^;<]+);").expect("pattern"));

#[derive(Clone, Default)]
pub struct Builder {
    sets: Vec<(String, Value, Site)>,
    equal: Vec<(String, Value)>,
    limits: Vec<String>,
    unclear: bool,
    locks: bool,
}

fn getter(name: &str) -> String {
    let bare = ["get", "is"].iter().find_map(|start| {
        name.strip_prefix(start)
            .filter(|rest| rest.starts_with(|letter: char| letter.is_uppercase()))
    });
    let Some(bare) = bare else { return name.to_string() };
    let mut letters = bare.chars();
    letters
        .next()
        .map(|first| first.to_lowercase().chain(letters).collect())
        .unwrap_or_default()
}

impl Walk<'_> {
    fn mapped_entity(&self, class: &str) -> Option<String> {
        let index = &self.program().index;
        let ancestors = index.ancestors(class);
        std::iter::once(class)
            .chain(ancestors.order.iter().map(|name| &**name))
            .find_map(|name| {
                let header = index.header(name);
                let signature = header.class()?.signature.clone()?;
                ENTITY.captures(&signature).map(|found| found[1].to_string())
            })
    }

    pub fn mapper_call(&mut self, at: Site, member: &Member, arguments: &[Value], fixed: bool) -> Option<Value> {
        let class = if fixed {
            None
        } else {
            arguments.first().and_then(|this| self.class_made(this))
        };
        if member.owner.starts_with(WRAPPERS) || class.is_some_and(|class| class.starts_with(WRAPPERS)) {
            return self.wrapper_call(at, member, arguments);
        }
        if member
            .owner
            .starts_with("com/baomidou/mybatisplus/core/toolkit/Wrappers")
        {
            let made = self.make(None);
            self.builders.insert(made.clone(), Builder::default());
            return Some(made);
        }
        if self.owner(member).data != Data::Mapper {
            return None;
        }
        let found = self.program().declaration(&member.owner, &member.name, &member.desc);
        if let Some((owner, method)) = &found {
            return Some(self.statement_call(at, member, owner.method(*method), arguments));
        }
        let entity = self.mapped_entity(&member.owner)?;
        self.base_call(at, member, arguments, &entity)
    }

    fn statement_call(&mut self, at: Site, member: &Member, method: &Method, arguments: &[Value]) -> Value {
        let arguments = arguments.get(1..).unwrap_or_default();
        let text = |desc: &str| {
            let parts = annotations::strings(method.annotation(desc), "value");
            (!parts.is_empty()).then(|| parts.join(" "))
        };
        let bind = |name: &str| self.mapped_value(at, method, arguments, name);
        let mut bindings = Vec::new();
        let (select, update) = (text(SELECT), text(UPDATE));
        let Some(statement) = select.as_ref().or(update.as_ref()) else {
            self.locked = true;
            return self.make(None);
        };
        for name in super::statements::parameters(statement) {
            let value = bind(&name);
            bindings.push((name, value));
        }
        let bind = |name: &str| {
            bindings
                .iter()
                .find(|(known, _)| known == name)
                .map_or(Value::Unknown, |(_, value)| value.clone())
        };
        let returned = returns(&member.desc);
        let number = entities::number(returned);
        let entity = object_name(returned).filter(|name| !number && self.program().index.is_project(name));
        let (library, lock) = (Library::MyBatis, Lock::None);
        let source = Source {
            library,
            entity,
            table: "",
            parts: entity.is_some(),
            lock,
            native: true,
        };
        if select.is_some() {
            let value = self.select(statement, &source, &bind);
            return if number || entity.is_some() {
                value
            } else {
                self.make(None)
            };
        }
        self.update(
            statement,
            &Source {
                entity: None,
                parts: false,
                ..source
            },
            &bind,
            at,
        );
        self.make(None)
    }

    fn mapped_value(&self, at: Site, method: &Method, arguments: &[Value], name: &str) -> Value {
        let path = name.trim_start_matches(':');
        let (first, rest) = path
            .split_once('.')
            .map_or((path, None), |(first, rest)| (first, Some(rest)));
        let lists = [
            &method.visible_parameter_annotations,
            &method.invisible_parameter_annotations,
        ];
        let named = |place: usize| {
            let own = lists
                .iter()
                .find_map(|list| list.get(place).and_then(|own| find(PARAM, own, &[])));
            let declared = || {
                method
                    .parameters
                    .get(place)
                    .and_then(|(name, _)| name.as_ref().map(ToString::to_string))
            };
            annotations::strings(own, "value").first().cloned().or_else(declared)
        };
        let of = |value: &Value, field: &str| self.read_field(value, field, at);
        if let Some(place) = (0..arguments.len()).find(|place| named(*place).as_deref() == Some(first)) {
            let value = &arguments[place];
            return rest.map_or_else(|| value.clone(), |field| of(value, field));
        }
        let [only] = arguments else { return Value::Unknown };
        let kinds = descriptor::arguments(&method.desc);
        let object = kinds
            .first()
            .and_then(|kind| object_name(kind))
            .filter(|kind| self.program().index.is_project(kind));
        if object.is_some() {
            of(only, first)
        } else {
            only.clone()
        }
    }

    fn base_call(&mut self, at: Site, member: &Member, arguments: &[Value], entity: &str) -> Option<Value> {
        let argument = arguments.get(1);
        match &*member.name {
            "selectById" | "getById" => {
                let id = self.world.tables.id(entity).unwrap_or_else(|| "id".to_string());
                let keys = vec![(names::plain(&id), argument?.clone())];
                let read = self.read(Library::MyBatis, Some(entity), entity, keys);
                Some(self.add_read(read, Lock::None))
            }
            "selectOne" | "getOne" | "selectList" | "list" => {
                let builder = argument.map_or(Some(Builder::default()), |wrapper| self.builders.get(wrapper).cloned());
                let Some(builder) = builder else {
                    self.locked = true;
                    return Some(self.make(None));
                };
                let keys = if builder.unclear { Vec::new() } else { builder.equal };
                let read = self.read(Library::MyBatis, Some(entity), entity, keys);
                Some(self.add_read(read, if builder.locks { Lock::Rows } else { Lock::None }))
            }
            "updateById" | "saveOrUpdate" | "updateBatchById" => {
                self.save(&argument?.clone(), Library::MyBatis, at);
                Some(self.make(None))
            }
            "insert" | "save" => {
                self.create(argument?);
                None
            }
            "update" => {
                let wrapper = arguments.last()?.clone();
                let whole = arguments.len() == 3 && argument != Some(&Value::Nothing);
                match self.builders.get(&wrapper).cloned().filter(|_| !whole) {
                    Some(builder) => self.wrapped_update(&builder, entity),
                    None => self.locked = true,
                }
                Some(self.make(None))
            }
            _ => None,
        }
    }

    fn wrapped_update(&mut self, builder: &Builder, entity: &str) {
        let sets = |column: &String| builder.sets.iter().any(|(set, _, _)| names::plain(set) == *column);
        let versioned = |column: &String| names::versions_a_row(column);
        let conditions: Vec<String> = builder
            .equal
            .iter()
            .map(|(column, _)| column.clone())
            .chain(builder.limits.iter().cloned())
            .collect();
        let claims = builder.equal.iter().any(|(column, _)| sets(column));
        let protected = builder.unclear || claims || conditions.iter().any(versioned);
        for (name, value, at) in builder.sets.iter().filter(|_| !protected) {
            let (column, shown) = (names::plain(name), name.clone());
            let limited = builder.limits.contains(&column);
            let (entity, table) = (Some(entity.to_string()), entity.to_string());
            let (keys, value, library) = (builder.equal.clone(), value.clone(), Library::MyBatis);
            self.judge_query(Query {
                library,
                entity,
                table,
                column,
                shown,
                value,
                keys,
                limited,
                at: *at,
            });
        }
        let transaction = self.context.transaction.filter(|_| !claims);
        if claims || transaction.is_some() {
            self.hold(transaction, builder.equal.clone());
        }
    }

    pub fn build(&mut self, wrapper: &Value, class: &str) {
        if class.starts_with(WRAPPERS) {
            self.builders.insert(wrapper.clone(), Builder::default());
        }
    }

    fn column_of(&self, value: &Value) -> Option<String> {
        match value {
            Value::Text(name) => Some(name.to_string()),
            _ => match self.function(value)? {
                Function::Reference { member, .. } => Some(getter(&member.name)),
                Function::Body { .. } => None,
            },
        }
    }

    fn wrapper_call(&mut self, at: Site, member: &Member, arguments: &[Value]) -> Option<Value> {
        let this = arguments.first()?.clone();
        let mut builder = self.builders.get(&this).cloned()?;
        let conditional = descriptor::arguments(&member.desc).first() == Some(&"Z");
        let pair = arguments.get(1 + usize::from(conditional)..).unwrap_or_default();
        let column = pair.first().and_then(|column| self.column_of(column));
        let value = pair.get(1).cloned().unwrap_or(Value::Unknown);
        match (&*member.name, column) {
            _ if conditional => builder.unclear = true,
            ("set", Some(column)) => builder.sets.push((column, value, at)),
            ("eq", Some(column)) => builder.equal.push((names::plain(&column), value)),
            (name, Some(column)) if LIMITS.contains(&name) => builder.limits.push(names::plain(&column)),
            ("last", Some(text)) if super::statements::locks_rows(&text) => builder.locks = true,
            ("last", Some(text)) if text.trim().to_ascii_lowercase().starts_with("limit") => {}
            (name, _) if HARMLESS.contains(&name) => {}
            _ => builder.unclear = true,
        }
        self.builders.insert(this.clone(), builder);
        Some(this)
    }
}
