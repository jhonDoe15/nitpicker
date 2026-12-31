//! What the checker found, turned into what the caller asked for. The engine's own types are filled in directly; any
//! other type reads the fields a request's answer would have.
use super::{Answer, Direct, Made};
use crate::typescript::types::server::{self, unescaped};
use serde_json::{Map, Number, Value, json};
use std::any::Any;
use std::rc::Rc;
use tsrs_ast::Symbol;
use tsrs_checker::{Checker, IndexInfo, LiteralValue, MappedType, ObjectFlags, Signature, Type, TypeFlags};
use tsrs_core::P;
use tsrs_core::stringutil::js_string_for_json;

pub enum Found {
    Type(Option<P<Type>>),
    Types(Vec<P<Type>>),
    Symbol(Option<P<Symbol>>),
    Symbols(Vec<Option<P<Symbol>>>),
    Signature(P<Signature>),
    Signatures(Vec<P<Signature>>),
    IndexInfo(Option<P<IndexInfo>>),
    IndexInfos(Vec<P<IndexInfo>>),
    Value(Value),
}

/// The value itself when the caller wants its type.
fn given<T: 'static, V: 'static>(value: V) -> Result<T, V> {
    let mut slot = Some(value);
    let found = (&mut slot as &mut dyn Any)
        .downcast_mut::<Option<T>>()
        .and_then(Option::take);
    found.ok_or(slot).map_err(|slot| slot.expect("the value was not taken"))
}

fn wants<T: 'static, V: 'static>() -> bool {
    std::any::TypeId::of::<T>() == std::any::TypeId::of::<V>()
}

/// A list as the callers write it: with or without `Option`, around the list or each item.
fn listed<T: 'static, V: 'static>(items: Vec<V>) -> Result<T, Vec<V>> {
    if wants::<T, Option<Vec<V>>>() {
        return given(Some(items)).map_err(Option::unwrap_or_default);
    }
    if wants::<T, Vec<Option<V>>>() {
        let items: Vec<Option<V>> = items.into_iter().map(Some).collect();
        return given(items).map_err(|items| items.into_iter().flatten().collect());
    }
    given(items)
}

fn wants_list<T: 'static, V: 'static>() -> bool {
    wants::<T, Option<Vec<V>>>() || wants::<T, Vec<Option<V>>>() || wants::<T, Vec<V>>()
}

const MISMATCH: &str = "the answer has another shape";

impl Direct {
    pub(super) fn delivered<T: Answer>(&mut self, checker: &mut Checker, found: Found) -> Result<T, String> {
        match found {
            Found::Type(kind) if wants::<T, Option<server::Type>>() => {
                let kind = kind.map(|kind| self.kind(checker, kind)).transpose()?;
                given(kind).map_err(|_| MISMATCH.to_string())
            }
            Found::Types(kinds) if wants_list::<T, server::Type>() => {
                let kinds = kinds
                    .into_iter()
                    .map(|kind| self.kind(checker, kind))
                    .collect::<Result<Vec<_>, _>>()?;
                listed(kinds).map_err(|_| MISMATCH.to_string())
            }
            Found::Symbol(symbol) if wants::<T, Option<server::Symbol>>() => {
                let symbol = symbol.map(|symbol| self.symbol(symbol)).transpose()?;
                given(symbol).map_err(|_| MISMATCH.to_string())
            }
            Found::Symbols(symbols) if wants::<T, Vec<Option<server::Symbol>>>() => {
                let symbols = symbols
                    .into_iter()
                    .map(|symbol| symbol.map(|symbol| self.symbol(symbol)).transpose())
                    .collect::<Result<Vec<_>, _>>()?;
                given(symbols).map_err(|_| MISMATCH.to_string())
            }
            Found::Symbols(symbols) if wants_list::<T, server::Symbol>() => {
                let symbols = symbols
                    .into_iter()
                    .flatten()
                    .map(|symbol| self.symbol(symbol))
                    .collect::<Result<Vec<_>, _>>()?;
                listed(symbols).map_err(|_| MISMATCH.to_string())
            }
            Found::Signature(signature) if wants::<T, Option<server::Signature>>() => {
                given(Some(self.signature(signature)?)).map_err(|_| MISMATCH.to_string())
            }
            Found::Signatures(signatures) if wants_list::<T, server::Signature>() => {
                let signatures = signatures
                    .into_iter()
                    .map(|signature| self.signature(signature))
                    .collect::<Result<Vec<_>, _>>()?;
                listed(signatures).map_err(|_| MISMATCH.to_string())
            }
            other => {
                let value = self.value(checker, other)?;
                serde_json::from_value(value).map_err(|error| error.to_string())
            }
        }
    }

    pub(super) fn value(&mut self, checker: &mut Checker, found: Found) -> Result<Value, String> {
        Ok(match found {
            Found::Value(value) => value,
            Found::Type(None) | Found::Symbol(None) | Found::IndexInfo(None) => Value::Null,
            Found::Type(Some(kind)) => self.kind_value(checker, kind)?,
            Found::Types(kinds) => kinds
                .into_iter()
                .map(|kind| self.kind_value(checker, kind))
                .collect::<Result<_, _>>()?,
            Found::Symbol(Some(symbol)) => self.symbol_value(symbol)?,
            Found::Symbols(symbols) => symbols
                .into_iter()
                .map(|symbol| symbol.map_or(Ok(Value::Null), |symbol| self.symbol_value(symbol)))
                .collect::<Result<_, _>>()?,
            Found::Signature(signature) => self.signature_value(signature)?,
            Found::Signatures(signatures) => signatures
                .into_iter()
                .map(|signature| self.signature_value(signature))
                .collect::<Result<_, _>>()?,
            Found::IndexInfo(Some(info)) => self.index_info(checker, info)?,
            Found::IndexInfos(infos) => infos
                .into_iter()
                .map(|info| self.index_info(checker, info))
                .collect::<Result<_, _>>()?,
        })
    }

    fn known_symbol(&mut self, symbol: P<Symbol>) -> u64 {
        let id = tsrs_ast::get_symbol_id(symbol).0;
        self.symbols.insert(id, symbol);
        id
    }

    pub(super) fn kind(&mut self, checker: &mut Checker, kind: P<Type>) -> Result<server::Type, String> {
        let id = u64::from(kind.id().0);
        self.types.insert(id, kind);
        let flags = kind.flags();
        let mut found = server::Type {
            id,
            flags: flags.bits(),
            object_flags: 0,
            symbol: kind.symbol().map(|symbol| self.known_symbol(symbol)),
            alias_symbol: kind
                .alias()
                .and_then(|alias| alias.symbol())
                .map(|symbol| self.known_symbol(symbol)),
            value: None,
            intrinsic_name: None,
            target: None,
            is_tuple: false,
        };
        let mut target = None;
        if flags.intersects(TypeFlags::Freshable) {
            if flags.intersects(TypeFlags::Literal) {
                found.value = kind.as_literal_type().value().and_then(literal);
            }
        } else if flags.intersects(TypeFlags::Object) {
            let object = kind.object_flags();
            found.object_flags = (object - ObjectFlags::WeakTypeMemo).bits();
            found.is_tuple = tsrs_checker::is_tuple_type_exported(kind);
            if object.intersects(ObjectFlags::Reference) {
                target = kind.target();
            }
            if object.intersects(ObjectFlags::Mapped) {
                self.mapped(checker, kind);
            }
        } else if flags.intersects(TypeFlags::UniqueESSymbol | TypeFlags::UnionOrIntersection) {
        } else if flags.intersects(TypeFlags::Index) {
            target = kind.as_index_type().target();
        } else if flags.intersects(TypeFlags::StringMapping) {
            target = kind.as_string_mapping_type().target();
        } else if flags.intersects(TypeFlags::Intrinsic) {
            let name = kind.as_intrinsic_type().intrinsic_name();
            found.intrinsic_name = Some(name.to_string()).filter(|name| !name.is_empty());
        }
        found.target = target.map(|target| u64::from(target.id().0));
        Ok(found)
    }

    /// A request resolves the parts of a mapped type to describe it, and later answers can depend on that.
    fn mapped(&mut self, checker: &mut Checker, kind: P<Type>) {
        let mapped = kind.as_mapped_type();
        MappedType::resolve_components(checker, kind);
        let parts = [
            mapped.type_parameter(),
            mapped.constraint_type(),
            mapped.name_type(),
            mapped.template_type(),
        ];
        for part in parts.into_iter().flatten() {
            self.types.insert(u64::from(part.id().0), part);
        }
    }

    fn kind_value(&mut self, checker: &mut Checker, kind: P<Type>) -> Result<Value, String> {
        let found = self.kind(checker, kind)?;
        let mut fields = Map::new();
        fields.insert("id".into(), json!(found.id));
        fields.insert("flags".into(), json!(found.flags));
        fields.insert("objectFlags".into(), json!(found.object_flags));
        fields.insert("isTupleType".into(), json!(found.is_tuple));
        let optional = [
            ("symbol", found.symbol.map(Value::from)),
            ("aliasSymbol", found.alias_symbol.map(Value::from)),
            ("value", found.value),
            ("intrinsicName", found.intrinsic_name.map(Value::from)),
            ("target", found.target.map(Value::from)),
            (
                "readonly",
                tsrs_checker::is_tuple_type_target(kind).then(|| json!(kind.as_tuple_type().is_readonly())),
            ),
        ];
        fields.extend(
            optional
                .into_iter()
                .filter_map(|(name, value)| Some((name.to_string(), value?))),
        );
        Ok(Value::Object(fields))
    }

    /// The symbol as described the first time it was in an answer.
    pub(super) fn made_symbol(&mut self, symbol: P<Symbol>, made: &mut Made) -> Result<Rc<server::Symbol>, String> {
        let id = self.known_symbol(symbol);
        if let Some(known) = made.get(&id) {
            debug_assert_eq!(**known, self.symbol(symbol)?, "a symbol changed after it was described");
            return Ok(Rc::clone(known));
        }
        let described = Rc::new(self.symbol(symbol)?);
        made.insert(id, Rc::clone(&described));
        Ok(described)
    }

    fn symbol(&mut self, symbol: P<Symbol>) -> Result<server::Symbol, String> {
        Ok(server::Symbol {
            id: self.known_symbol(symbol),
            name: unescaped(tsrs_ast::escape_symbol_name(&js_string_for_json(symbol.name()))),
            flags: symbol.flags().bits(),
            declarations: symbol
                .declarations()
                .iter()
                .map(|node| self.handle(*node))
                .collect::<Result<_, _>>()?,
            value_declaration: symbol.value_declaration().map(|node| self.handle(node)).transpose()?,
        })
    }

    fn symbol_value(&mut self, symbol: P<Symbol>) -> Result<Value, String> {
        let found = self.symbol(symbol)?;
        let mut value = json!({
            "id": found.id,
            "name": tsrs_ast::escape_symbol_name(&js_string_for_json(symbol.name())),
            "flags": found.flags,
            "checkFlags": symbol.check_flags().bits(),
            "declarations": found.declarations,
        });
        if let Some(declaration) = found.value_declaration {
            value["valueDeclaration"] = Value::from(declaration);
        }
        Ok(value)
    }

    pub(super) fn signature(&mut self, signature: P<Signature>) -> Result<server::Signature, String> {
        let id = signature.id().0 as u64;
        let declaration = match self.signatures.get(&id) {
            Some((_, declaration)) => declaration.clone(),
            None => {
                let declaration = signature.declaration().map(|node| self.handle(node)).transpose()?;
                self.signatures.insert(id, (signature, declaration.clone()));
                declaration
            }
        };
        Ok(server::Signature { id, declaration })
    }

    fn signature_value(&mut self, signature: P<Signature>) -> Result<Value, String> {
        let found = self.signature(signature)?;
        let mut value = json!({ "id": found.id });
        if let Some(declaration) = found.declaration {
            value["declaration"] = Value::from(declaration);
        }
        Ok(value)
    }

    fn index_info(&mut self, checker: &mut Checker, info: P<IndexInfo>) -> Result<Value, String> {
        let key = self.kind_value(checker, info.key_type())?;
        let value = self.kind_value(checker, info.value_type())?;
        Ok(json!({ "keyType": key, "valueType": value, "isReadonly": info.is_readonly() }))
    }
}

fn literal(value: LiteralValue) -> Option<Value> {
    Some(match value {
        LiteralValue::String(text) => Value::from(js_string_for_json(text).into_owned()),
        LiteralValue::Number(number) => numeric(number.0),
        LiteralValue::Boolean(value) => Value::from(value),
        LiteralValue::BigInt(number) => Value::from(number.to_string()),
    })
}

/// A number as JSON text carries it: whole numbers without a fraction, and names for what JSON has no number for.
fn numeric(number: f64) -> Value {
    if number.is_nan() {
        return Value::from("NaN");
    }
    if number.is_infinite() {
        return Value::from(if number > 0.0 { "+Infinity" } else { "-Infinity" });
    }
    let is_whole = number.fract() == 0.0 && !(number == 0.0 && number.is_sign_negative());
    if is_whole && (0.0..18_446_744_073_709_551_616.0).contains(&number) {
        return Value::from(number as u64);
    }
    if is_whole && (-9_223_372_036_854_775_808.0..0.0).contains(&number) {
        return Value::from(number as i64);
    }
    Number::from_f64(number).map_or(Value::Null, Value::Number)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_literal_reads_as_the_source_wrote_it() {
        let stored = tsrs_core::stringutil::encode_js_string("\u{FDD0}").into_owned().leak();
        assert_eq!(literal(LiteralValue::String(stored)), Some(Value::from("\u{FDD0}")));
    }
}
