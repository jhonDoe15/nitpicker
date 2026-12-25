//! What `functional/prefer-immutable-types` asks the compiler: the members of a type with the names and flags the
//! compiler keeps, index signatures, type arguments, the shape of a generic target, conditional roots and the type
//! text is-immutable-type matches its overrides against.
pub mod readonly;

use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::server::{Signature, Type};
use serde::Deserialize;
use serde_json::json;
use std::rc::Rc;

#[derive(Default)]
struct NamedAnswers(std::collections::HashMap<(&'static str, u64, String), serde_json::Value>);

/// `AddUndefined | NoTruncation | OmitParameterModifiers | UseFullyQualifiedType | WriteArrayAsGenericType |
/// WriteArrowStyleSignature | WriteTypeArgumentsOfSignature`.
const OVERRIDE_TEXT_FLAGS: u32 = 1 | 2 | 32 | 64 | 8192 | 131_072 | 262_144;

/// A property symbol with its name as the compiler stores it (`getEscapedName()`).
#[derive(Deserialize, Default, Clone, Debug)]
pub struct Member {
    pub id: u64,
    #[serde(rename = "name")]
    pub escaped: String,
    #[serde(default)]
    pub flags: u32,
    #[serde(default, rename = "checkFlags")]
    pub check_flags: u32,
    #[serde(default)]
    pub declarations: Vec<String>,
    #[serde(default, rename = "valueDeclaration")]
    pub value_declaration: Option<String>,
}

impl Member {
    /// `getName()`: the escaped name without the extra underscore of names that start with two.
    pub fn name(&self) -> String {
        crate::typescript::types::server::unescaped(self.escaped.clone())
    }
}

#[derive(Deserialize, Clone)]
pub struct IndexInfo {
    #[serde(rename = "valueType")]
    pub value: Type,
    #[serde(default, rename = "isReadonly")]
    pub readonly: bool,
}

/// The generic type a reference instantiates, with what the reference itself does not carry.
#[derive(Deserialize, Default, Clone, Copy)]
pub struct Target {
    #[serde(default, rename = "objectFlags")]
    pub object_flags: u32,
    #[serde(default)]
    pub readonly: bool,
}

#[derive(Deserialize)]
struct ConditionalRoot {
    #[serde(rename = "checkType")]
    check: Type,
    #[serde(rename = "extendsType")]
    extends: Type,
}

impl Types {
    /// `getPropertiesOfType`, the names as stored.
    pub fn members(&mut self, kind: &Type) -> Rc<Vec<Member>> {
        let found: Option<Vec<Member>> = self.about("getPropertiesOfType:members", kind.id, json!({ "type": kind.id }));
        Rc::new(found.unwrap_or_default())
    }

    /// `getPropertyOfType` by the stored name: names that start with two underscores are looked up among the
    /// properties, as ts-api-utils does.
    pub fn member_named(&mut self, kind: &Type, escaped: &str) -> Option<Member> {
        if escaped.starts_with("__") {
            return self
                .members(kind)
                .iter()
                .find(|member| member.escaped == escaped)
                .cloned();
        }
        self.named("getPropertyOfType", kind.id, escaped)
    }

    /// `getIndexInfoOfType` for the string or the number index.
    pub fn index_info(&mut self, kind: &Type, number: bool) -> Option<IndexInfo> {
        let method = if number {
            "getIndexInfoOfType:number"
        } else {
            "getIndexInfoOfType:string"
        };
        self.about(method, kind.id, json!({ "type": kind.id, "kind": u8::from(number) }))
    }

    /// The generic target of a reference, when the type is one.
    pub fn target_shape(&mut self, kind: &Type) -> Option<Target> {
        kind.target?;
        self.about("getTargetOfType:shape", kind.id, json!({ "objectId": kind.id }))
    }

    /// `checker.getTypeOfPropertyOfType(type, name)`.
    pub fn property_type(&mut self, kind: &Type, name: &str) -> Option<Type> {
        self.named("getTypeOfPropertyOfType", kind.id, name)
    }

    /// A question about one property of a type by name, asked once per run: type ids stay valid for the session.
    fn named<T: serde::de::DeserializeOwned + Default>(&mut self, method: &'static str, kind: u64, name: &str) -> T {
        let key = (method, kind, name.to_string());
        let known = self
            .stores
            .get(&std::any::TypeId::of::<NamedAnswers>())
            .and_then(|stored| stored.downcast_ref::<NamedAnswers>());
        if let Some(found) = known.and_then(|answers| answers.0.get(&key)) {
            return serde_json::from_value(found.clone()).unwrap_or_default();
        }
        let found: Result<serde_json::Value, String> = self.session.ask(method, json!({ "type": kind, "name": name }));
        let found = self.answered(found);
        if self.refused.is_none() {
            let stored = self
                .stores
                .entry(std::any::TypeId::of::<NamedAnswers>())
                .or_insert_with(|| Box::new(NamedAnswers::default()));
            if let Some(answers) = stored.downcast_mut::<NamedAnswers>() {
                answers.0.insert(key, found.clone());
            }
        }
        serde_json::from_value(found).unwrap_or_default()
    }

    /// The check and extends types of the root of a conditional type.
    pub fn conditional_root(&mut self, kind: &Type) -> Option<(Type, Type)> {
        let found: Option<ConditionalRoot> =
            self.about("getRootOfConditionalType", kind.id, json!({ "objectId": kind.id }));
        found.map(|root| (root.check, root.extends))
    }

    /// The type as is-immutable-type writes it before it matches overrides.
    pub fn override_text(&mut self, kind: &Type) -> String {
        self.about(
            "typeToString:overrides",
            kind.id,
            json!({ "type": kind.id, "flags": OVERRIDE_TEXT_FLAGS }),
        )
    }

    pub fn is_overload_implementation(&mut self, handle: &str) -> bool {
        let found: Result<Option<bool>, String> = self
            .session
            .ask("isImplementationOfOverload", json!({ "location": handle }));
        self.answered(found).unwrap_or(false)
    }

    /// The return types of the call signatures of a type.
    pub fn call_return_types(&mut self, kind: &Type) -> Vec<Type> {
        let signatures: Option<Vec<Signature>> =
            self.about("getSignaturesOfType", kind.id, json!({ "type": kind.id, "kind": 0 }));
        let mut found = Vec::new();
        for signature in signatures.unwrap_or_default() {
            match self.return_type(&signature) {
                Some(returned) => found.push(returned),
                None => self.refuse("a call signature has no return type"),
            }
        }
        found
    }

    /// `getTypeOfSymbol`.
    pub fn symbol_type(&mut self, symbol: u64) -> Option<Type> {
        self.about("getTypeOfSymbol", symbol, json!({ "symbol": symbol }))
    }

    /// The parameters of the signature `getResolvedSignature` picks for a call, by its handle.
    pub fn resolved_parameters(&mut self, call: &str) -> Option<Vec<Member>> {
        let found: Result<Option<Signature>, String> =
            self.session.ask("getResolvedSignature", json!({ "location": call }));
        let signature = self.answered(found)?;
        let parameters: Result<Option<Vec<Member>>, String> = self
            .session
            .ask("getParametersOfSignature", json!({ "objectId": signature.id }));
        self.answered(parameters)
    }
}
