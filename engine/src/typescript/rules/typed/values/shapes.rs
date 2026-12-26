//! What a value's type is for: an error, an abort signal, a socket, a limit on concurrent work or an object of a
//! named package.
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::nodes::parse_handle;
use crate::typescript::types::server::Type;
use crate::typescript::types::tables::{kind, object_flags, type_flags};
use std::collections::HashSet;

const NOTHING: u32 = type_flags::NULL | type_flags::UNDEFINED | type_flags::VOID;
const PRIMITIVE: u32 = type_flags::STRING_LIKE | type_flags::NUMBER_LIKE | type_flags::BOOLEAN_LIKE;

/// The extent of a name without the type written after it.
pub fn name_extent(identifier: Node) -> (u32, u32) {
    let length = identifier.name().map_or(0, |name| name.len() as u32);
    (identifier.start(), identifier.end().min(identifier.start() + length))
}

fn function_kind(node: Node) -> u32 {
    match node.kind() {
        "ArrowFunctionExpression" => kind::ARROW_FUNCTION,
        "FunctionExpression" => kind::FUNCTION_EXPRESSION,
        _ => kind::IDENTIFIER,
    }
}

/// The package of the wanted ones whose folder holds a declaration.
fn package_of<'n>(declaration: &str, wanted: &[&'n str]) -> Option<&'n str> {
    let (_, _, path) = parse_handle(declaration)?;
    let below = path.split("/node_modules/").skip(1);
    let mut folders = below
        .filter_map(|rest| rest.strip_prefix("@types/").unwrap_or(rest).split_once('/'))
        .map(|(folder, _)| folder);
    folders.find_map(|folder| wanted.iter().copied().find(|name| *name == folder))
}

impl Types {
    fn is_error(&mut self, kind: &Type) -> bool {
        let parts = self.union_members(kind);
        parts
            .iter()
            .filter(|part| part.flags & (NOTHING | type_flags::ANY_OR_UNKNOWN) == 0)
            .any(|part| {
                let Some(apparent) = self.apparent(part) else {
                    return false;
                };
                self.property(&apparent, "message").is_some() && self.property(&apparent, "name").is_some()
            })
    }

    /// Whether a parameter can hold an error.
    pub fn is_error_parameter(&mut self, parameter: Node) -> bool {
        let (start, end) = name_extent(parameter);
        self.type_at(start, end).is_some_and(|kind| self.is_error(&kind))
    }

    /// Whether a function, or a name of one, stands where a callback is wanted that takes an error first.
    pub fn is_passed_an_error(&mut self, callback: Node) -> bool {
        let wanted = self.contextual_type(function_kind(callback), callback.start(), callback.end());
        let parts = wanted.map(|wanted| self.union_members(&wanted)).unwrap_or_default();
        let signatures: Vec<_> = parts.iter().flat_map(|part| self.call_signatures(part)).collect();
        signatures.iter().any(|signature| {
            let first = self.signature_parameters(signature).into_iter().next();
            let kind = first.and_then(|first| self.symbol_type_at(&first, callback.start(), callback.end()));
            kind.is_some_and(|kind| self.is_error(&kind))
        })
    }

    pub fn is_abort_signal(&mut self, kind: &Type) -> bool {
        self.union_members(kind).iter().any(|part| {
            let named = self.symbol(part).map(|symbol| symbol.name.clone());
            named.or_else(|| self.alias_name(part)).as_deref() == Some("AbortSignal")
        })
    }

    /// Whether a declared name holds an abort signal; `None` without types.
    pub fn declares_abort_signal(&mut self, identifier: Node) -> Option<bool> {
        let (start, end) = name_extent(identifier);
        let kind = self.type_at(start, end)?;
        Some(self.is_abort_signal(&kind))
    }

    /// Whether the value's type, or a type it extends, goes by one of the names; `None` when the type is `any`.
    pub fn extends_named(&mut self, node: Node, names: &[&str]) -> Option<bool> {
        let kind = self.type_at(node.start(), node.end())?;
        if kind.flags & type_flags::ANY != 0 {
            return None;
        }
        let mut pending = self.union_members(&kind);
        let mut seen: HashSet<u64> = pending.iter().map(|part| part.id).collect();
        let mut index = 0;
        while index < pending.len() {
            let part = pending[index].clone();
            index += 1;
            if self
                .symbol(&part)
                .is_some_and(|symbol| names.contains(&symbol.name.as_str()))
            {
                return Some(true);
            }
            if part.object_flags & object_flags::CLASS_OR_INTERFACE != 0 {
                pending.extend(self.base_types(&part).into_iter().filter(|base| seen.insert(base.id)));
            }
        }
        Some(false)
    }

    fn is_scheduler(&mut self, kind: &Type) -> bool {
        let named = self.symbol(kind).is_some_and(|symbol| symbol.name == "SchedulerLike");
        named
            || self
                .apparent(kind)
                .is_some_and(|apparent| self.property(&apparent, "schedule").is_some())
    }

    /// Whether an argument of an RxJS operator is a number and not a scheduler; `None` when its type is not known.
    pub fn is_concurrency_limit(&mut self, node: Node) -> Option<bool> {
        let kind = self.type_at(node.start(), node.end())?;
        if kind.flags & type_flags::ANY_OR_UNKNOWN != 0 {
            return None;
        }
        let members = self.union_members(&kind);
        let numeric = members.iter().any(|member| member.flags & type_flags::NUMBER_LIKE != 0);
        Some(numeric && !members.iter().any(|member| self.is_scheduler(member)))
    }

    /// The first of the wanted packages that declares the value's type, one of its members or the alias it was
    /// written as.
    pub fn package_among<'n>(&mut self, node: Node, wanted: &[&'n str]) -> Option<&'n str> {
        let kind = self.type_at(node.start(), node.end())?;
        let mut kinds = vec![kind.clone()];
        if kind.flags & type_flags::UNION_OR_INTERSECTION != 0 {
            kinds.extend(self.parts(&kind).iter().cloned());
        }
        kinds.iter().find_map(|kind| {
            let mut declarations = self
                .symbol(kind)
                .map(|symbol| symbol.declarations.clone())
                .unwrap_or_default();
            declarations.extend(
                self.alias_symbol(kind)
                    .map(|alias| alias.declarations)
                    .unwrap_or_default(),
            );
            declarations
                .iter()
                .find_map(|declaration| package_of(declaration, wanted))
        })
    }

    /// Whether the value, when it is there, is always an object; false when its type is not known.
    pub fn is_always_object(&mut self, node: Node) -> bool {
        self.holds_only(node, type_flags::OBJECT)
    }

    /// Whether the value, when it is there, is always text, a number or a boolean.
    pub fn is_always_primitive(&mut self, node: Node) -> bool {
        self.holds_only(node, PRIMITIVE)
    }

    fn holds_only(&mut self, node: Node, flags: u32) -> bool {
        let members = self.non_nullable_members(node.start(), node.end()).unwrap_or_default();
        !members.is_empty() && members.iter().all(|member| member.flags & flags != 0)
    }

    pub fn is_callable(&mut self, node: Node) -> bool {
        let kind = self.type_at(node.start(), node.end());
        kind.is_some_and(|kind| self.signature_count(&kind, false) > 0)
    }

    /// Whether the value is text or a `URL`.
    pub fn is_address(&mut self, node: Node) -> bool {
        let Some(kind) = self.type_at(node.start(), node.end()) else {
            return false;
        };
        kind.flags & type_flags::STRING_LIKE != 0 || self.symbol(&kind).is_some_and(|symbol| symbol.name == "URL")
    }
}

#[cfg(test)]
mod tests {
    use super::package_of;

    #[test]
    fn a_declaration_names_its_package() {
        let wanted = ["pino", "winston"];
        assert_eq!(
            package_of("1.2.#3./p/node_modules/pino/pino.d.ts", &wanted),
            Some("pino")
        );
        assert_eq!(
            package_of("1.2.#3./p/node_modules/@types/winston/index.d.ts", &wanted),
            Some("winston")
        );
        assert_eq!(
            package_of("1.2.#3./p/node_modules/x/node_modules/pino/pino.d.ts", &wanted),
            Some("pino")
        );
        assert_eq!(package_of("1.2.#3./p/node_modules/pino-http/index.d.ts", &wanted), None);
        assert_eq!(package_of("1.2.#3./p/src/pino/index.ts", &wanted), None);
    }
}
