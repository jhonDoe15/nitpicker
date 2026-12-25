//! `query-builders.mts`: the relations a TypeORM `createQueryBuilder` chain joins with `leftJoinAndSelect` or
//! `innerJoinAndSelect`, followed through aliases and through a builder held in a variable of the same block.
use super::relation_types::{Joined, declared_in_package, instance_of, relation_named, type_argument_of};
use super::{JoinSite, Joins, Orm};
use crate::typescript::rules::security_values::{member_name, string_value, variable_of};
use crate::typescript::rules::support::nodes::chained_call;
use crate::typescript::rules::support::view::Node;
use crate::typescript::types::server::Type;
use std::collections::HashMap;

const BUILDER: &str = "createQueryBuilder";
const FROM: &str = "from";
const CLONE: &str = "clone";
const BLOCKS: [&str; 4] = ["BlockStatement", "Program", "StaticBlock", "SwitchCase"];
const JOIN_SELECTS: [&str; 2] = ["leftJoinAndSelect", "innerJoinAndSelect"];

struct Alias {
    key: String,
    kind: Option<Type>,
}

fn calls_after(node: Node) -> Vec<Node> {
    std::iter::successors(chained_call(node), |call| chained_call(*call)).collect()
}

fn enclosing_block(node: Node) -> Option<Node> {
    node.ancestors().find(|ancestor| BLOCKS.contains(&ancestor.kind()))
}

fn callee_name(call: Node) -> Option<String> {
    call.node("callee").and_then(member_name)
}

fn argument_text(call: Node, index: usize) -> Option<String> {
    string_value(call.list("arguments").get(index).copied().flatten())
}

impl<'s> Joins<'_, '_, 's> {
    /// `heldIn`: the calls chained on reads of the variable a builder (or its chain) is stored in, in its block.
    fn held_in(&self, node: Node<'s>) -> Vec<Node<'s>> {
        let declarator = calls_after(node).last().copied().unwrap_or(node).parent();
        let Some(id) = declarator
            .filter(|declarator| declarator.is("VariableDeclarator"))
            .and_then(|declarator| declarator.node("id"))
            .filter(|id| id.is("Identifier"))
        else {
            return Vec::new();
        };
        let Some(variable) = variable_of(self.scopes, id) else {
            return Vec::new();
        };
        let block = declarator.and_then(enclosing_block);
        self.scopes
            .references(variable)
            .into_iter()
            .filter(|reference| {
                reference.identifier != id && reference.read && enclosing_block(reference.identifier) == block
            })
            .map(|reference| calls_after(reference.identifier))
            .filter(|calls| {
                calls
                    .first()
                    .is_some_and(|first| callee_name(*first).as_deref() != Some(CLONE))
            })
            .flatten()
            .collect()
    }

    fn root_alias(&self, builder: Node<'s>) -> Option<(String, Alias)> {
        let alias = argument_text(builder, 0).or_else(|| argument_text(builder, 1))?;
        let kind = type_argument_of(&mut self.types.borrow_mut(), builder);
        Some((
            alias,
            Alias {
                key: String::new(),
                kind,
            },
        ))
    }

    fn from_alias(&self, call: Node<'s>) -> Option<(String, Alias)> {
        let source = call.list("arguments").first().copied().flatten();
        let alias = argument_text(call, 1)?;
        let source = source?;
        Some((
            alias,
            Alias {
                key: String::new(),
                kind: instance_of(&mut self.types.borrow_mut(), source),
            },
        ))
    }

    fn joined_relation(&self, aliases: &mut HashMap<String, Alias>, call: Node<'s>) -> Option<(String, bool)> {
        let property = argument_text(call, 0);
        let alias = argument_text(call, 1);
        let segments: Vec<&str> = property
            .as_deref()
            .map(|property| property.split('.').collect())
            .unwrap_or_default();
        let (owner, name) = (segments.first().copied(), segments.get(1).copied());
        let parent = owner.and_then(|owner| aliases.get(owner));
        let relation = match (parent, name) {
            (Some(parent), Some(name)) if segments.len() == 2 => {
                relation_named(&mut self.types.borrow_mut(), parent.kind.as_ref(), name)
            }
            _ => None,
        };
        let (parent, name, relation, alias) = (parent?, name?, relation?, alias?);
        let key = if parent.key.is_empty() {
            name.to_string()
        } else {
            format!("{}.{name}", parent.key)
        };
        aliases.insert(
            alias,
            Alias {
                key: key.clone(),
                kind: relation.target,
            },
        );
        Some((key, relation.many))
    }

    fn visit(&self, aliases: &mut HashMap<String, Alias>, call: Node<'s>) -> Option<(String, bool)> {
        let name = callee_name(call);
        if name.as_deref() == Some(FROM) {
            if let Some((alias, entry)) = self.from_alias(call) {
                aliases.insert(alias, entry);
            }
        }
        if name.as_deref().is_some_and(|name| JOIN_SELECTS.contains(&name)) {
            self.joined_relation(aliases, call)
        } else {
            None
        }
    }

    /// `isQueryBuilder`: a TypeORM `createQueryBuilder` call.
    pub fn is_query_builder(&self, call: Node<'s>) -> bool {
        let callee = call.node("callee").filter(|callee| callee.is("MemberExpression"));
        callee.and_then(member_name).as_deref() == Some(BUILDER)
            && declared_in_package(&mut self.types.borrow_mut(), call, &["typeorm"])
    }

    /// `builderJoins`: what the builder's chains join; reported at the last to-many join, else at the builder.
    pub fn builder_joins(&self, builder: Node<'s>) -> JoinSite<'s> {
        let mut aliases: HashMap<String, Alias> = self.root_alias(builder).into_iter().collect();
        let mut calls = calls_after(builder);
        calls.extend(self.held_in(builder));
        let mut joins: Vec<(Node<'s>, (String, bool))> = Vec::new();
        for call in calls {
            if let Some(join) = self.visit(&mut aliases, call) {
                joins.push((call, join));
            }
        }
        let node = joins
            .iter()
            .rev()
            .find(|(_, (_, many))| *many)
            .map_or(builder, |(call, _)| *call);
        let mut joined = Joined::default();
        for (_, (key, many)) in joins {
            joined.set(key, many);
        }
        JoinSite {
            orm: Orm::TypeOrm,
            node,
            joined,
        }
    }
}
