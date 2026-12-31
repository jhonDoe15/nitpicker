//! The questions themselves, by the names and parameters the API server gives them.
use super::Direct;
use super::answers::Found;
use serde_json::{Value, json};
use tsrs_ast::{Node, Symbol, SymbolFlags};
use tsrs_checker::{Checker, ContextFlags, Signature, SignatureKind, Type, TypeFlags, TypeFormatFlags};
use tsrs_core::P;
use tsrs_core::jsnum::Number;
use tsrs_core::stringutil::encode_js_string;

fn number(question: &Value, field: &str) -> Result<u64, String> {
    question[field].as_u64().ok_or_else(|| format!("{field} is missing"))
}

fn text<'q>(question: &'q Value, field: &str) -> Result<&'q str, String> {
    question[field].as_str().ok_or_else(|| format!("{field} is missing"))
}

fn flags(question: &Value, field: &str) -> u32 {
    question[field].as_u64().unwrap_or_default() as u32
}

impl Direct {
    fn asked_type(&self, question: &Value, field: &str) -> Result<P<Type>, String> {
        let id = number(question, field)?;
        self.types
            .get(&id)
            .copied()
            .ok_or_else(|| format!("type {id} was never named in an answer"))
    }

    fn asked_symbol(&self, question: &Value) -> Result<P<Symbol>, String> {
        let id = number(question, "symbol")?;
        self.symbols
            .get(&id)
            .copied()
            .ok_or_else(|| format!("symbol {id} was never named in an answer"))
    }

    fn asked_signature(&self, question: &Value, field: &str) -> Result<P<Signature>, String> {
        let id = number(question, field)?;
        self.signatures
            .get(&id)
            .map(|(signature, _)| *signature)
            .ok_or_else(|| format!("signature {id} was never named in an answer"))
    }

    fn asked_node(&mut self, question: &Value) -> Result<P<Node>, String> {
        self.node(text(question, "location")?)
    }

    fn asked_nodes(&mut self, question: &Value) -> Result<Vec<P<Node>>, String> {
        let locations = question["locations"].as_array().ok_or("locations is missing")?;
        locations
            .iter()
            .map(|location| self.node(location.as_str().ok_or("a location is not text")?))
            .collect()
    }

    pub(super) fn found(&mut self, checker: &mut Checker, method: &str, question: &Value) -> Result<Found, String> {
        let about_type = self.about_type(checker, method, question)?;
        let about_symbol = match about_type {
            None => self.about_symbol(checker, method, question)?,
            found => found,
        };
        let found = match about_symbol {
            None => self.about_node(checker, method, question)?,
            found => found,
        };
        let found = match found {
            None => self.about_signature(checker, method, question)?,
            found => found,
        };
        found.ok_or_else(|| format!("the engine cannot ask the linked compiler for {method}"))
    }

    fn about_node(&mut self, checker: &mut Checker, method: &str, question: &Value) -> Result<Option<Found>, String> {
        Ok(Some(match method {
            "getTypeAtLocation" => Found::Type(Some(checker.get_type_at_location(self.asked_node(question)?))),
            "getTypeAtLocations" => {
                let nodes = self.asked_nodes(question)?;
                Found::Types(
                    nodes
                        .into_iter()
                        .map(|node| checker.get_type_at_location(node))
                        .collect(),
                )
            }
            "getSymbolAtLocation" => Found::Symbol(checker.get_symbol_at_location_exported(self.asked_node(question)?)),
            "getSymbolsAtLocations" => {
                let nodes = self.asked_nodes(question)?.into_iter();
                Found::Symbols(
                    nodes
                        .map(|node| checker.get_symbol_at_location_exported(node))
                        .collect(),
                )
            }
            #[cfg(test)]
            "getSymbolsAtPositions" => {
                let file = self.program.get_source_file(text(question, "file")?);
                let file = file.ok_or("the file is not in the program")?;
                let positions = question["positions"].as_array().ok_or("positions is missing")?;
                let symbol_at = |position: &Value| {
                    let position = position.as_u64().unwrap_or_default() as u32;
                    let position = file.get_position_map().utf16_to_utf8(position);
                    checker.get_symbol_at_location_exported(tsrs_astnav::get_touching_property_name(file, position))
                };
                Found::Symbols(positions.iter().map(symbol_at).collect())
            }
            "getSymbolOfNode" => Found::Symbol(checker.get_symbol_of_node_exported(self.asked_node(question)?)),
            "getShorthandAssignmentValueSymbol" => {
                Found::Symbol(checker.get_shorthand_assignment_value_symbol(Some(self.asked_node(question)?)))
            }
            "getContextualType" => {
                Found::Type(checker.get_contextual_type_exported(self.asked_node(question)?, ContextFlags::None))
            }
            "getTypeFromTypeNode" => Found::Type(Some(
                checker.get_type_from_type_node_exported(self.asked_node(question)?),
            )),
            "getResolvedSignature" => {
                Found::Signature(checker.get_resolved_signature_exported(self.asked_node(question)?))
            }
            "getSignatureFromDeclaration" => {
                Found::Signature(checker.get_signature_from_declaration_exported(self.asked_node(question)?))
            }
            "isImplementationOfOverload" => {
                let node = self.asked_node(question)?;
                Found::Value(Value::from(
                    tsrs_ast::is_function_like(node)
                        && tsrs_checker::emitresolver::is_implementation_of_overload(checker, node),
                ))
            }
            _ => return Ok(None),
        }))
    }

    fn about_symbol(&mut self, checker: &mut Checker, method: &str, question: &Value) -> Result<Option<Found>, String> {
        Ok(Some(match method {
            "getTypeOfSymbol" => Found::Type(Some(checker.get_type_of_symbol_exported(self.asked_symbol(question)?))),
            "getDeclaredTypeOfSymbol" => Found::Type(Some(
                checker.get_declared_type_of_symbol_exported(self.asked_symbol(question)?),
            )),
            "getTypeOfSymbolAtLocation" => {
                let symbol = self.asked_symbol(question)?;
                Found::Type(checker.get_type_of_symbol_at_location(symbol, Some(self.asked_node(question)?)))
            }
            "getAliasedSymbol" => Found::Symbol(Some(checker.get_aliased_symbol(self.asked_symbol(question)?))),
            "getExportsOfModule" => {
                let mut exports = checker.get_exports_of_module_exported(self.asked_symbol(question)?);
                exports.sort_by(|left, right| checker.compare_symbols_exported(Some(*left), Some(*right)));
                Found::Symbols(exports.into_iter().map(Some).collect())
            }
            "getJsDocTags" => {
                let tags = tsrs_ls::get_symbol_jsdoc_tags(Some(self.asked_symbol(question)?));
                Found::Value(
                    tags.into_iter()
                        .map(|tag| json!({ "name": tag.name, "text": tag.text }))
                        .collect(),
                )
            }
            "resolveName" => {
                let meaning = SymbolFlags::from_bits_retain(flags(question, "meaning"));
                let excluded = question["excludeGlobals"].as_bool().unwrap_or_default();
                let name = text(question, "name")?;
                Found::Symbol(checker.resolve_name_exported(name, None, meaning, excluded))
            }
            _ => return Ok(None),
        }))
    }

    fn about_signature(
        &mut self,
        checker: &mut Checker,
        method: &str,
        question: &Value,
    ) -> Result<Option<Found>, String> {
        Ok(Some(match method {
            "getReturnTypeOfSignature" => Found::Type(Some(
                checker.get_return_type_of_signature_exported(self.asked_signature(question, "objectId")?),
            )),
            "getParametersOfSignature" => {
                let signature = self.asked_signature(question, "objectId")?;
                Found::Symbols(signature.parameters().iter().copied().map(Some).collect())
            }
            "getParameterType" => {
                let signature = self.asked_signature(question, "signature")?;
                let index = number(question, "index")? as usize;
                Found::Type(Some(checker.get_type_at_position_exported(signature, index)))
            }
            "getTypePredicateOfSignature" => {
                let signature = self.asked_signature(question, "signature")?;
                let Some(predicate) = checker.get_type_predicate_of_signature_exported(signature) else {
                    return Ok(Some(Found::Value(Value::Null)));
                };
                let index = predicate.parameter_index().map_or(-1, |index| index as i64);
                let mut value = json!({ "kind": predicate.kind() as i32, "parameterIndex": index });
                if let Some(kind) = predicate.type_() {
                    value["type"] = self.value(checker, Found::Type(Some(kind)))?;
                }
                Found::Value(value)
            }
            _ => return Ok(None),
        }))
    }

    fn about_type(&mut self, checker: &mut Checker, method: &str, question: &Value) -> Result<Option<Found>, String> {
        let by_object = |direct: &Direct| direct.asked_type(question, "objectId");
        let by_type = |direct: &Direct| direct.asked_type(question, "type");
        Ok(Some(match method {
            "getNonNullableType" => Found::Type(Some(checker.get_non_nullable_type(by_object(self)?))),
            "getApparentType" => Found::Type(Some(checker.get_apparent_type_exported(by_object(self)?))),
            "getBaseConstraintOfType" => Found::Type(checker.get_base_constraint_of_type_exported(by_type(self)?)),
            "getTargetOfType" => {
                let kind = by_object(self)?;
                let targeted =
                    TypeFlags::Object | TypeFlags::TypeParameter | TypeFlags::Index | TypeFlags::StringMapping;
                if !kind.flags().intersects(targeted) {
                    return Err("a type of this kind has no target".to_string());
                }
                Found::Type(kind.target())
            }
            "getTypesOfType" => {
                let kind = by_object(self)?;
                let composed = TypeFlags::UnionOrIntersection | TypeFlags::TemplateLiteral;
                if !kind.flags().intersects(composed) {
                    return Err("a type of this kind has no parts".to_string());
                }
                Found::Types(kind.types().to_vec())
            }
            "getAliasTypeArgumentsOfType" => {
                let arguments = by_object(self)?.alias().map(|alias| alias.type_arguments().to_vec());
                Found::Types(arguments.unwrap_or_default())
            }
            "getTypeArguments" => {
                let kind = by_type(self)?;
                if kind.try_as_type_reference().is_none() {
                    return Err("a type of this kind has no type arguments".to_string());
                }
                Found::Types(checker.get_type_arguments_exported(kind).to_vec())
            }
            "getBaseTypes" => Found::Types(checker.get_base_types_exported(by_type(self)?).to_vec()),
            "getSymbolOfType" => Found::Symbol(by_object(self)?.symbol()),
            "getAliasSymbolOfType" => Found::Symbol(by_object(self)?.alias().and_then(|alias| alias.symbol())),
            "getPropertiesOfType" => {
                let properties = checker.get_properties_of_type_exported(by_type(self)?);
                Found::Symbols(properties.iter().copied().map(Some).collect())
            }
            "getPropertyOfType" => Found::Symbol(
                checker.get_property_of_type_exported(by_type(self)?, &encode_js_string(text(question, "name")?)),
            ),
            "getTypeOfPropertyOfType" => Found::Type(
                checker
                    .get_type_of_property_of_type_exported(by_type(self)?, &encode_js_string(text(question, "name")?)),
            ),
            "getSignaturesOfType" => {
                let kind = match number(question, "kind")? {
                    0 => SignatureKind::Call,
                    _ => SignatureKind::Construct,
                };
                Found::Signatures(checker.get_signatures_of_type_exported(by_type(self)?, kind).to_vec())
            }
            "getIndexInfosOfType" => {
                Found::IndexInfos(checker.get_index_infos_of_type_exported(by_type(self)?).to_vec())
            }
            "getIndexInfoOfType" => {
                let key = match number(question, "kind")? {
                    0 => checker.get_string_type(),
                    _ => checker.get_number_type(),
                };
                Found::IndexInfo(checker.get_index_info_of_type_exported(by_type(self)?, key))
            }
            "getRootOfConditionalType" => {
                let kind = by_object(self)?;
                if !kind.flags().intersects(TypeFlags::Conditional) {
                    return Err("the type is not conditional".to_string());
                }
                let root = kind
                    .as_conditional_type()
                    .root()
                    .ok_or("a conditional type has no root")?;
                let check = self.value(checker, Found::Type(root.check_type()))?;
                let extends = self.value(checker, Found::Type(root.extends_type()))?;
                Found::Value(json!({ "checkType": check, "extendsType": extends }))
            }
            "isArrayType" => Found::Value(Value::from(checker.is_array_type_exported(by_type(self)?))),
            "isArrayLikeType" => Found::Value(Value::from(checker.is_array_like_type_exported(by_type(self)?))),
            "isTypeAssignableTo" => {
                let (source, target) = (
                    self.asked_type(question, "source")?,
                    self.asked_type(question, "target")?,
                );
                Found::Value(Value::from(checker.is_type_assignable_to_exported(source, target)))
            }
            "typeToString" => {
                let kind = by_type(self)?;
                let place = question["location"]
                    .as_str()
                    .map(|handle| self.node(handle))
                    .transpose()?;
                let format = match flags(question, "flags") {
                    0 => TypeFormatFlags::AllowUniqueESSymbolType | TypeFormatFlags::UseAliasDefinedOutsideCurrentScope,
                    given => TypeFormatFlags::from_bits_retain(given),
                };
                Found::Value(Value::from(
                    checker.type_to_string_ex_exported(kind, place, format, None),
                ))
            }
            "getStringLiteralType" => Found::Type(Some(
                checker.get_string_literal_type_exported(&encode_js_string(text(question, "value")?)),
            )),
            "getNumberLiteralType" => {
                let value = question["value"].as_f64().ok_or("value is not a number")?;
                Found::Type(Some(checker.get_number_literal_type_exported(Number(value))))
            }
            "getFalseType" => Found::Type(Some(checker.get_false_type())),
            "getBigIntType" => Found::Type(Some(checker.get_big_int_type())),
            "getNullType" => Found::Type(Some(checker.get_null_type())),
            "getUndefinedType" => Found::Type(Some(checker.get_undefined_type())),
            _ => return Ok(None),
        }))
    }
}
