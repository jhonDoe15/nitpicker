//! `entity-relations.mts`: TypeORM and MikroORM many-to-one relations whose join column no index starts with.
use crate::typescript::rules::persistence::orm_bindings::{
    Orm, merged_properties, object_of, orm_of, properties_of, static_key_name, value_of,
};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::urls::values::string_value;
use std::collections::{HashMap, HashSet};

const RELATION: &[&str] = &["ManyToOne"];
const PRIMARY: &[&str] = &["PrimaryColumn", "PrimaryGeneratedColumn", "PrimaryKey"];
const VIEWS: &[&str] = &["ViewEntity"];
const CLASS_INDEXES: &[&str] = &["Index", "Unique"];
const COLUMNS: &[&str] = &["Column", "Property"];
const JOIN_COLUMN: &[&str] = &["JoinColumn"];
const MIKRO_COLUMN_KEYS: [&str; 4] = ["joinColumn", "fieldName", "joinColumns", "fieldNames"];

pub struct Unindexed<'s> {
    pub node: Node<'s>,
    pub orm: Orm,
    pub property: String,
}

struct Use<'s> {
    orm: Orm,
    call: Node<'s>,
}

struct Relation<'s> {
    orm: Orm,
    call: Node<'s>,
    member: Node<'s>,
    options: HashMap<String, Node<'s>>,
}

fn literal_of(value: Option<Node>) -> Value {
    value
        .filter(|value| value.is("Literal"))
        .map_or(Value::Null, |value| value.get("value"))
}

fn is_false(value: Option<Node>) -> bool {
    literal_of(value) == Value::Bool(false)
}

fn is_truthy(value: Option<Node>) -> bool {
    let literal = literal_of(value);
    literal == Value::Bool(true)
        || (matches!(literal, Value::Text(..))
            && value
                .and_then(|value| value.text("value"))
                .is_some_and(|text| !text.is_empty()))
}

fn snake_case(name: &str) -> String {
    name.chars()
        .map(|letter| {
            if letter.is_ascii_uppercase() {
                format!("_{}", letter.to_ascii_lowercase())
            } else {
                letter.to_string()
            }
        })
        .collect()
}

fn first_member(arrow: Node) -> Option<String> {
    let body = arrow.node("body").filter(|body| body.is("ArrayExpression"))?;
    body.list("elements")
        .first()
        .copied()
        .flatten()
        .filter(|first| first.is("MemberExpression"))
        .and_then(static_key_name)
}

struct Entities<'c, 'a, 's> {
    scopes: &'c Scopes<'a, 's>,
}

impl<'s> Entities<'_, '_, 's> {
    fn maybe_value(&self, node: Option<Node<'s>>) -> Option<Node<'s>> {
        node.map(|node| value_of(self.scopes, node))
    }

    fn decorators_of(&self, node: Node<'s>, names: &[&str]) -> Vec<Use<'s>> {
        node.nodes("decorators")
            .into_iter()
            .filter_map(|decorator| {
                let call = decorator.node("expression").filter(|call| call.is("CallExpression"))?;
                let (orm, _) = orm_of(self.scopes, call.node("callee")?, names)?;
                Some(Use { orm, call })
            })
            .collect()
    }

    fn options_of(&self, call: Node<'s>) -> HashMap<String, Node<'s>> {
        let properties = merged_properties(self.scopes, &call.nodes("arguments"));
        properties
            .values()
            .filter_map(|property| {
                Some((
                    static_key_name(property)?,
                    value_of(self.scopes, property.node("value")?),
                ))
            })
            .collect()
    }

    fn first_string(&self, value: Option<Node<'s>>) -> Option<String> {
        let outer = self.maybe_value(value);
        let node = match outer {
            Some(outer) if outer.is("ArrayExpression") => {
                self.maybe_value(outer.list("elements").first().copied().flatten())
            }
            _ => outer,
        };
        if let Some(object) = node.filter(|node| node.is("ObjectExpression")) {
            let name = properties_of(self.scopes, Some(object))
                .get("name")
                .and_then(|property| property.node("value"));
            return string_value(self.maybe_value(name));
        }
        string_value(node)
    }

    fn leading_column(&self, call: Node<'s>) -> Option<String> {
        for argument in call
            .nodes("arguments")
            .into_iter()
            .map(|argument| value_of(self.scopes, argument))
        {
            if argument.is("ArrayExpression") {
                return self.first_string(Some(argument));
            }
            if argument.is("ArrowFunctionExpression") {
                return first_member(argument);
            }
            if argument.is("ObjectExpression")
                && let Some(listed) = properties_of(self.scopes, Some(argument)).get("properties")
            {
                return self.first_string(listed.node("value"));
            }
        }
        None
    }

    fn join_column_names(&self, relation: &Relation<'s>) -> Vec<Option<String>> {
        let name = static_key_name(relation.member);
        let shown = name.clone().unwrap_or_else(|| "undefined".to_string());
        if relation.orm == Orm::TypeOrm {
            let joined = self
                .decorators_of(relation.member, JOIN_COLUMN)
                .into_iter()
                .next()
                .and_then(|found| found.call.nodes("arguments").first().copied());
            return vec![
                name,
                joined.and_then(|joined| self.first_string(Some(joined))),
                Some(format!("{shown}Id")),
            ];
        }
        let mut names = vec![name];
        names.extend(
            MIKRO_COLUMN_KEYS
                .iter()
                .filter_map(|key| relation.options.get(*key))
                .map(|value| self.first_string(Some(*value))),
        );
        names.push(Some(format!("{}_id", snake_case(&shown))));
        names
    }

    fn is_partial(&self, call: Node<'s>) -> bool {
        call.nodes("arguments").into_iter().any(|argument| {
            properties_of(self.scopes, object_of(self.scopes, Some(argument)))
                .get("where")
                .is_some()
        })
    }

    fn column_options(&self, member: Node<'s>) -> HashMap<String, Node<'s>> {
        let column = self
            .decorators_of(member, COLUMNS)
            .into_iter()
            .next()
            .or_else(|| self.decorators_of(member, RELATION).into_iter().next());
        column.map(|column| self.options_of(column.call)).unwrap_or_default()
    }

    fn relation_of(&self, member: Node<'s>) -> Option<Relation<'s>> {
        let found = self
            .decorators_of(member, RELATION)
            .into_iter()
            .next()
            .filter(|_| member.is("PropertyDefinition"))?;
        let options = self.options_of(found.call);
        let no_foreign_key = if found.orm == Orm::TypeOrm {
            "createForeignKeyConstraints"
        } else {
            "createForeignKeyConstraint"
        };
        let kept = !is_false(options.get("persist").copied()) && !is_false(options.get(no_foreign_key).copied());
        kept.then_some(Relation {
            orm: found.orm,
            call: found.call,
            member,
            options,
        })
    }

    fn member_names(&self, member: Node<'s>) -> Vec<String> {
        if let Some(relation) = self.relation_of(member) {
            return self
                .join_column_names(&relation)
                .into_iter()
                .flatten()
                .filter(|name| !name.is_empty())
                .collect();
        }
        let options = self.column_options(member);
        let named = options.get("name").or_else(|| options.get("fieldName")).copied();
        let key = if member.has("key") {
            static_key_name(member)
        } else {
            None
        };
        [key, string_value(named)]
            .into_iter()
            .flatten()
            .filter(|name| !name.is_empty())
            .collect()
    }

    fn is_primary(&self, member: Node<'s>) -> bool {
        !self.decorators_of(member, PRIMARY).is_empty()
            || literal_of(self.column_options(member).get("primary").copied()) == Value::Bool(true)
    }

    fn is_indexed_member(&self, member: Node<'s>) -> bool {
        let options = self.column_options(member);
        self.decorators_of(member, CLASS_INDEXES)
            .iter()
            .any(|found| !self.is_partial(found.call))
            || is_truthy(options.get("index").copied())
            || is_truthy(options.get("unique").copied())
    }

    fn shares_name(&self, other: Node<'s>, names: &HashSet<String>) -> bool {
        self.member_names(other).iter().any(|name| names.contains(name))
    }

    fn is_covered(&self, member: Node<'s>, class: Node<'s>, members: &[Node<'s>]) -> bool {
        let names: HashSet<String> = self.member_names(member).into_iter().collect();
        let primary = members.iter().copied().find(|other| self.is_primary(*other));
        if primary.is_some_and(|primary| self.shares_name(primary, &names)) {
            return true;
        }
        let leading = self
            .decorators_of(class, CLASS_INDEXES)
            .into_iter()
            .filter(|found| !self.is_partial(found.call))
            .map(|found| self.leading_column(found.call));
        leading.into_iter().flatten().any(|name| names.contains(&name))
            || members
                .iter()
                .any(|other| self.shares_name(*other, &names) && self.is_indexed_member(*other))
    }
}

/// `unindexedRelations`: the relations of a class (not a view entity) that no primary key or index covers.
pub fn unindexed_relations<'s>(scopes: &Scopes<'_, 's>, class: Node<'s>) -> Vec<Unindexed<'s>> {
    let entities = Entities { scopes };
    if !entities.decorators_of(class, VIEWS).is_empty() {
        return Vec::new();
    }
    let members = class.node("body").map(|body| body.nodes("body")).unwrap_or_default();
    members
        .iter()
        .filter_map(|member| {
            let relation = entities.relation_of(*member)?;
            if entities.is_covered(*member, class, &members) {
                return None;
            }
            Some(Unindexed {
                node: relation.call,
                orm: relation.orm,
                property: static_key_name(relation.member)?,
            })
        })
        .collect()
}
