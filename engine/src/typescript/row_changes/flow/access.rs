//! What a property of a value stands for.
use super::Flow;
use crate::typescript::row_changes::models::{Field, Inside};
use crate::typescript::row_changes::values::syntax::{entries, key};
use crate::typescript::row_changes::values::{At, Doc, Library, Selection, Value};
use oxc_ast::AstKind;
use oxc_ast::ast::{AssignmentTarget, ClassElement, Expression, MethodDefinitionKind};

impl<'a> Flow<'_, 'a> {
    pub fn member(&mut self, object: Value, name: &str) -> Value {
        match object {
            Value::Doc(doc) => self.field(&doc, name),
            Value::Object(at) => self.property_of(at, name),
            Value::Record(entries) => entries.get(name).cloned().unwrap_or(Value::Unknown),
            Value::Module(file) => self.export(file, name, 0),
            Value::Instance(class) => self.instance_member(class, name),
            Value::Class(class) => self.static_member(class, name),
            Value::Imported(Library::Mongoose, found) if &*found == "models" => Value::Nothing,
            Value::Imported(library, found) if &*found != "connection" => Value::Imported(library, name.into()),
            Value::Model { model, .. } if name == "prototype" => Value::doc(Doc::of(model)),
            _ => Value::Unknown,
        }
    }

    fn field(&mut self, doc: &Doc, name: &str) -> Value {
        let Some(inside) = self.world.at(doc.model, &doc.path) else {
            return Value::Unknown;
        };
        let mut child = doc.clone();
        child.path.push(name.to_string());
        let field = match inside {
            Inside::Map => return Value::Unknown,
            Inside::Fields(fields) => fields.get(name).cloned(),
        };
        match field {
            Some(Field::Nested(_) | Field::Sub(_) | Field::Map) => Value::doc(child),
            Some(Field::List(element)) => match *element {
                Field::Nested(_) | Field::Sub(_) => Value::list(Value::doc(child)),
                Field::Ref(target) => self.populated(doc, name, &target).map_or(Value::Unknown, Value::list),
                _ => Value::Unknown,
            },
            Some(Field::Ref(target)) => self.populated(doc, name, &target).unwrap_or(Value::Unknown),
            Some(Field::Association { model, many }) => match doc.populated.get(name) {
                Some(selection) => {
                    let mut row = Doc::of(model);
                    row.selection = selection.clone();
                    let row = Value::doc(row);
                    if many { Value::list(row) } else { row }
                }
                None => Value::Unknown,
            },
            _ => Value::Unknown,
        }
    }

    fn populated(&mut self, doc: &Doc, name: &str, target: &str) -> Option<Value> {
        let path = doc
            .path
            .iter()
            .map(String::as_str)
            .chain([name])
            .collect::<Vec<_>>()
            .join(".");
        let selection: Selection = doc.populated.get(&path)?.clone();
        let model = self.world.named(target, Some(Library::Mongoose))?;
        let mut row = Doc::of(model);
        row.selection = selection;
        Some(Value::doc(row))
    }

    fn property_of(&mut self, at: At, name: &str) -> Value {
        let project = self.project;
        let file = &project.files[at.0];
        let AstKind::ObjectExpression(object) = file.kind(at.1) else {
            return Value::Unknown;
        };
        let (found, open) = entries(object);
        if let Some((_, value)) = found.into_iter().find(|(found, _)| *found == name) {
            return self.eval(at.0, value);
        }
        // Properties set later on the name that holds the object, as in the index file of the Sequelize command line.
        let parent = file.nodes.semantic.nodes().parent_node(at.1);
        let AstKind::VariableDeclarator(declarator) = parent.kind() else {
            return Value::Unknown;
        };
        let Some(symbol) = declarator.id.get_binding_identifier().and_then(|id| id.symbol_id.get()) else {
            return Value::Unknown;
        };
        let mut computed = false;
        for use_at in file.nodes.uses(symbol).collect::<Vec<_>>() {
            let member = file.nodes.semantic.nodes().parent_node(use_at);
            let assignment = file.nodes.semantic.nodes().parent_node(member.id());
            let AstKind::AssignmentExpression(assignment) = assignment.kind() else {
                continue;
            };
            match &assignment.left {
                AssignmentTarget::StaticMemberExpression(target) if target.property.name == name => {
                    return self.eval(at.0, &assignment.right);
                }
                AssignmentTarget::ComputedMemberExpression(_) => computed = true,
                _ => {}
            }
        }
        if computed && !open {
            let found = self.world.named(name, Some(Library::Sequelize));
            return found.map_or(Value::Unknown, |model| Value::Model {
                model,
                selection: Selection::default(),
            });
        }
        Value::Unknown
    }

    /// A method or an injected member of a class of the project.
    fn instance_member(&mut self, class: At, name: &str) -> Value {
        let Some(found) = self.class(class) else {
            return Value::Unknown;
        };
        for element in &found.body.body {
            match element {
                ClassElement::MethodDefinition(method) if key(&method.key) == Some(name) && !method.r#static => {
                    return Value::Function((class.0, method.value.node_id.get()));
                }
                ClassElement::MethodDefinition(method) if method.kind == MethodDefinitionKind::Constructor => {
                    for parameter in &method.value.params.items {
                        if parameter.accessibility.is_none() && !parameter.readonly {
                            continue;
                        }
                        let Some(id) = parameter.pattern.get_binding_identifier() else {
                            continue;
                        };
                        if id.name == name {
                            return self.injected(class.0, parameter);
                        }
                    }
                }
                ClassElement::PropertyDefinition(property) if key(&property.key) == Some(name) => {
                    if let Some(value) = &property.value {
                        return self.eval(class.0, value);
                    }
                }
                _ => {}
            }
        }
        Value::Unknown
    }

    fn static_member(&mut self, class: At, name: &str) -> Value {
        if name == "prototype"
            && let Some(core) = self.sequelize_class(class, 0)
        {
            let model = self.class_model(class, Library::Sequelize, core);
            return Value::doc(Doc::of(model));
        }
        let Some(found) = self.class(class) else {
            return Value::Unknown;
        };
        let method = found.body.body.iter().find_map(|element| match element {
            ClassElement::MethodDefinition(method) if key(&method.key) == Some(name) && method.r#static => {
                Some(method.value.node_id.get())
            }
            _ => None,
        });
        method.map_or(Value::Unknown, |id| Value::Function((class.0, id)))
    }

    /// What a parameter of a constructor is handed by the framework, from its decorator or type.
    pub fn injected(&mut self, file: usize, parameter: &'a oxc_ast::ast::FormalParameter<'a>) -> Value {
        for (name, arguments) in crate::typescript::row_changes::models::classes::decorator(&parameter.decorators) {
            if name != "InjectModel" {
                continue;
            }
            let Some(given) = arguments.first().and_then(|argument| argument.as_expression()) else {
                return Value::Unknown;
            };
            let model = match given {
                Expression::StringLiteral(text) => self.world.named(text.value.as_str().unwrap_or_default(), None),
                Expression::StaticMemberExpression(member) if member.property.name == "name" => {
                    match self.eval(file, &member.object) {
                        Value::Class(class) => self.injected_class(class),
                        _ => None,
                    }
                }
                other => match self.eval(file, other) {
                    Value::Class(class) => self.injected_class(class),
                    Value::Model { model, .. } => Some(model),
                    _ => None,
                },
            };
            return model.map_or(Value::Unknown, |model| Value::Model {
                model,
                selection: Selection::default(),
            });
        }
        let Some(annotation) = &parameter.type_annotation else {
            return Value::Unknown;
        };
        let oxc_ast::ast::TSType::TSTypeReference(reference) = &annotation.type_annotation else {
            return Value::Unknown;
        };
        let name = reference.type_name.to_string();
        let project = self.project;
        let Some(symbol) = project.files[file].root_symbol(&name) else {
            return Value::Unknown;
        };
        match self.name(file, symbol) {
            Value::Class(class) => Value::Instance(class),
            _ => Value::Unknown,
        }
    }

    fn injected_class(&mut self, class: At) -> Option<usize> {
        if let Some(core) = self.sequelize_class(class, 0) {
            return Some(self.class_model(class, Library::Sequelize, core));
        }
        self.world.model_at.get(&class).copied()
    }
}
