//! ts-api-utils 2 `isPropertyReadonlyInType` (MIT) on the compiler's answers: whether a property of a type cannot
//! be written, through unions, intersections, readonly index signatures, tuples, mapped types and the property's
//! declarations. A mapped type without a modifier of its own reads the checker's readonly flag of the property.
use super::Member;
use crate::typescript::rules::support::static_value::{Js, coerce};
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::nodes::{NodeTable, parse_handle};
use crate::typescript::types::server::Type;
use crate::typescript::types::tables::{kind, node_flags, object_flags, symbol_flags, type_flags};
use std::sync::Arc;

/// `CheckFlags.Readonly`.
const READONLY_CHECK: u32 = 8;

/// `String(+name) === name`.
fn is_numeric_name(name: &str) -> bool {
    coerce::string_of(&Js::Num(coerce::string_number(name))).as_deref() == Some(name)
}

fn is_tuple_index(name: &str) -> bool {
    name == "0"
        || (name.starts_with(|first: char| ('1'..='9').contains(&first))
            && name.bytes().all(|byte| byte.is_ascii_digit()))
}

fn is_javascript(path: &str) -> bool {
    [".js", ".jsx", ".mjs", ".cjs"]
        .iter()
        .any(|extension| path.ends_with(extension))
}

impl Types {
    fn constituents(&mut self, kind: &Type, flag: u32) -> Vec<Type> {
        if kind.flags & flag == 0 {
            return vec![kind.clone()];
        }
        self.parts(kind).to_vec()
    }

    pub fn is_property_readonly_in_type(&mut self, kind: &Type, name: &str) -> bool {
        let (mut seen_property, mut seen_readonly_signature) = (false, false);
        for part in self.constituents(kind, type_flags::UNION) {
            if self.member_named(&part, name).is_none() {
                let number = if is_numeric_name(name) {
                    self.index_info(&part, true)
                } else {
                    None
                };
                let index = number.or_else(|| self.index_info(&part, false));
                if index.is_some_and(|index| index.readonly) {
                    if seen_property {
                        return true;
                    }
                    seen_readonly_signature = true;
                }
            } else if seen_readonly_signature || self.is_readonly_in_intersection(&part, name) {
                return true;
            } else {
                seen_property = true;
            }
        }
        false
    }

    fn is_readonly_in_intersection(&mut self, kind: &Type, name: &str) -> bool {
        for part in self.constituents(kind, type_flags::INTERSECTION) {
            let Some(property) = self.member_named(&part, name) else {
                continue;
            };
            if property.flags & symbol_flags::TRANSIENT != 0 {
                if is_tuple_index(name)
                    && part.flags & type_flags::OBJECT != 0
                    && part.object_flags & object_flags::REFERENCE != 0
                {
                    let target = self.target_shape(&part).unwrap_or_default();
                    if target.object_flags & object_flags::TUPLE != 0 {
                        if target.readonly {
                            return true;
                        }
                        continue;
                    }
                }
                match self.mapped_readonly(&part, name, &property) {
                    Some(true) => return true,
                    Some(false) => continue,
                    None => {}
                }
            }
            if property.flags & symbol_flags::VALUE_MODULE != 0 || self.has_readonly_declaration(&property) {
                return true;
            }
        }
        false
    }

    /// `isReadonlyPropertyFromMappedType`: the mapped type's own modifier, else the readonly flag the checker
    /// gave the property from the type it maps. That flag is the original's answer unless the keys are renamed or
    /// the mapped property is readonly in only some of its declarations; such files go back to the plugin rule.
    fn mapped_readonly(&mut self, kind: &Type, name: &str, property: &Member) -> Option<bool> {
        if kind.flags & type_flags::OBJECT == 0 || kind.object_flags & object_flags::MAPPED == 0 {
            return None;
        }
        let symbol = self.symbol(kind);
        let Some(declaration) = symbol.as_ref().and_then(|symbol| symbol.declarations.first().cloned()) else {
            self.refuse("a mapped type has no declaration");
            return None;
        };
        let (index, _, path) = parse_handle(&declaration)?;
        let table = self.table_of(path)?;
        let well_known = name
            .strip_prefix("__@")
            .is_some_and(|rest| !rest.is_empty() && !rest.contains('@'));
        if let Some(token) = table.child(index, "readonlyToken").filter(|_| !well_known) {
            return Some(table.kind(token) != kind::MINUS_TOKEN);
        }
        if table.child(index, "nameType").is_some() {
            self.refuse("a mapped type renames its keys, which the modifiers type is asked by");
            return None;
        }
        let flagged = property.check_flags & READONLY_CHECK != 0;
        if !flagged && self.has_readonly_declaration(property) {
            self.refuse("a mapped property is readonly in only some of the types it maps");
            return None;
        }
        Some(flagged)
    }

    /// `symbolHasReadonlyDeclaration`.
    fn has_readonly_declaration(&mut self, property: &Member) -> bool {
        if property.flags & symbol_flags::ACCESSOR == symbol_flags::GET_ACCESSOR {
            return true;
        }
        for declaration in &property.declarations {
            let Some((index, declared, path)) = parse_handle(declaration) else {
                continue;
            };
            let Some(table) = self.table_of(path) else { return false };
            if is_javascript(path) && table.flags(index) & node_flags::HAS_JS_DOC != 0 {
                self.refuse("a JavaScript declaration has a documentation comment");
                return false;
            }
            let readonly = match declared {
                kind::VARIABLE_DECLARATION => table
                    .parent(index)
                    .is_some_and(|list| table.flags(list) & node_flags::CONST != 0),
                kind::CALL_EXPRESSION => {
                    self.refuse("a property is declared by a call");
                    return false;
                }
                kind::ENUM_MEMBER => true,
                kind::PROPERTY_ASSIGNMENT | kind::SHORTHAND_PROPERTY_ASSIGNMENT => {
                    self.is_in_const_context(&table, index, path)
                }
                _ => table.has_modifier(index, kind::READONLY_KEYWORD),
            };
            if readonly {
                return true;
            }
        }
        false
    }

    /// `isInConstContext` from a property of an object literal.
    fn is_in_const_context(&mut self, table: &Arc<NodeTable>, node: u32, path: &str) -> bool {
        let mut current = node;
        loop {
            let Some(parent) = table.parent(current) else {
                return false;
            };
            match table.kind(parent) {
                kind::ARRAY_LITERAL_EXPRESSION
                | kind::OBJECT_LITERAL_EXPRESSION
                | kind::PARENTHESIZED_EXPRESSION
                | kind::TEMPLATE_EXPRESSION => {
                    current = parent;
                }
                kind::AS_EXPRESSION | kind::TYPE_ASSERTION_EXPRESSION => return is_const_assertion(table, parent),
                kind::CALL_EXPRESSION => return self.is_const_argument(table, parent, current, path),
                kind::PROPERTY_ASSIGNMENT if table.child(parent, "initializer") == Some(current) => {
                    let Some(object) = table.parent(parent) else {
                        return false;
                    };
                    current = object;
                }
                kind::SHORTHAND_PROPERTY_ASSIGNMENT => {
                    let Some(object) = table.parent(parent) else {
                        return false;
                    };
                    current = object;
                }
                _ => return false,
            }
        }
    }

    /// The call branch of `isInConstContext`: the parameter the argument goes to is an instantiated symbol whose
    /// type has, at the argument's own index, a property the checker made readonly.
    fn is_const_argument(&mut self, table: &Arc<NodeTable>, call: u32, argument: u32, path: &str) -> bool {
        let Some(position) = table
            .listed(call, "arguments")
            .iter()
            .position(|listed| *listed == argument)
        else {
            return false;
        };
        let Some(parameters) = self.resolved_parameters(&table.handle(call, path)) else {
            return false;
        };
        let Some(parameter) = parameters
            .get(position)
            .filter(|parameter| parameter.flags & symbol_flags::TRANSIENT != 0)
        else {
            return false;
        };
        let Some(parameter_type) = self.symbol_type(parameter.id) else {
            return false;
        };
        let members = self.members(&parameter_type);
        members.get(position).is_some_and(|member| {
            member.flags & symbol_flags::TRANSIENT != 0 && member.check_flags & READONLY_CHECK != 0
        })
    }
}

fn is_const_assertion(table: &NodeTable, assertion: u32) -> bool {
    let Some(written) = table
        .child(assertion, "type")
        .filter(|written| table.kind(*written) == kind::TYPE_REFERENCE)
    else {
        return false;
    };
    table
        .child(written, "typeName")
        .is_some_and(|name| table.kind(name) == kind::IDENTIFIER && table.text(name).as_deref() == Some("const"))
}
