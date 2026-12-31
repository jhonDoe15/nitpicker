//! Models written as classes: `@Schema` of NestJS, Typegoose, `sequelize-typescript` and `extends Model`.
use super::schema::timestamps;
use super::{Field, Model, Shape};
use crate::typescript::row_changes::flow::Flow;
use crate::typescript::row_changes::values::syntax::{bare, is_false, is_true, object, property, string};
use crate::typescript::row_changes::values::{At, Library, Value};
use oxc_ast::AstKind;
use oxc_ast::ast::{Class, ClassElement, Decorator, Expression, MethodDefinitionKind, PropertyDefinition, TSType};
use oxc_semantic::NodeId;

const COLUMNS: [&str; 6] = ["Prop", "prop", "Column", "PrimaryKey", "ForeignKey", "CreatedAt"];
const ONE: [&str; 2] = ["BelongsTo", "HasOne"];
const MANY: [&str; 2] = ["HasMany", "BelongsToMany"];

pub fn decorator<'a, 'd>(
    decorators: &'d [Decorator<'a>],
) -> impl Iterator<Item = (&'d str, &'d [oxc_ast::ast::Argument<'a>])> {
    decorators.iter().filter_map(|decorator| match &decorator.expression {
        Expression::Identifier(name) => Some((name.name.as_str(), [].as_slice())),
        Expression::CallExpression(call) => match &call.callee {
            Expression::Identifier(name) => Some((name.name.as_str(), call.arguments.as_slice())),
            _ => None,
        },
        _ => None,
    })
}

fn is_primitive(kind: Option<&TSType>) -> bool {
    match kind {
        None => false,
        Some(TSType::TSUnionType(union)) => union.types.iter().all(|one| {
            matches!(one, TSType::TSNullKeyword(_) | TSType::TSUndefinedKeyword(_)) || is_primitive(Some(one))
        }),
        Some(TSType::TSTypeReference(reference)) => {
            let text = reference.type_name.to_string();
            matches!(text.as_str(), "Date" | "Buffer" | "CreationOptional")
        }
        Some(kind) => matches!(
            kind,
            TSType::TSStringKeyword(_) | TSType::TSNumberKeyword(_) | TSType::TSBooleanKeyword(_)
        ),
    }
}

impl<'a> Flow<'_, 'a> {
    pub fn class(&self, at: At) -> Option<&'a Class<'a>> {
        match self.project.files[at.0].kind(at.1) {
            AstKind::Class(class) => Some(class),
            _ => None,
        }
    }

    /// Whether the class is a Sequelize model, itself or through its bases.
    pub fn sequelize_class(&mut self, at: At, depth: usize) -> Option<bool> {
        let base = &self.class(at)?.heritage.as_ref()?.expression;
        match self.eval(at.0, base) {
            Value::Imported(Library::Sequelize, name) if &*name == "Model" => {
                Some(self.project.files[at.0].parsed.text.contains("@sequelize/core"))
            }
            Value::Class(base) if depth < 8 => self.sequelize_class(base, depth + 1),
            _ => None,
        }
    }

    pub(super) fn enclosing_class(&self, file: usize, mut id: NodeId) -> Option<At> {
        let nodes = &self.project.files[file].nodes;
        loop {
            let (parent, kind) = nodes.above(id);
            if matches!(kind, AstKind::Class(_)) {
                return Some((file, parent));
            }
            if matches!(kind, AstKind::Program(_)) {
                return None;
            }
            id = parent;
        }
    }

    /// A class whose columns no file spells out may hold any field.
    pub(super) fn open_unread_classes(&mut self) {
        for model in self.world.model_at.values() {
            let model = &self.world.models[*model];
            let shape = &mut self.world.shapes[model.shape];
            if model.library == Library::Sequelize && !shape.columns_known {
                shape.open_fields = true;
            }
        }
    }

    /// The model that a class is, for Sequelize, or whose schema it spells out, for Mongoose.
    pub fn class_model(&mut self, at: At, library: Library, core: bool) -> usize {
        let key = (at.0, at.1);
        if let Some(model) = self.world.model_at.get(&key) {
            return *model;
        }
        let shape = self.world.add_shape(Shape::default());
        let name = self
            .class(at)
            .and_then(|class| class.id.as_ref())
            .map(|id| id.name.to_string());
        let model = self.world.add_model(Model {
            name: name.unwrap_or_default(),
            library,
            core,
            shape,
        });
        self.world.model_at.insert(key, model);
        let mut built = Shape::default();
        if library == Library::Sequelize {
            built.timestamps = ["createdAt", "updatedAt"].map(str::to_string).to_vec();
        }
        self.read_class(at, &mut built, 0);
        self.world.shapes[shape] = built;
        model
    }

    fn read_class(&mut self, at: At, shape: &mut Shape, depth: usize) {
        let Some(class) = self.class(at) else { return };
        shape.files.insert(at.0);
        if let Some(heritage) = &class.heritage {
            match self.eval(at.0, &heritage.expression) {
                Value::Imported(Library::Sequelize, name) if &*name == "Model" => {}
                Value::Class(base) if depth < 8 => self.read_class(base, shape, depth + 1),
                _ => shape.open_fields = true,
            }
        }
        for (name, arguments) in decorator(&class.decorators) {
            let options = arguments.first().and_then(|argument| argument.as_expression());
            match name {
                "Schema" => self.class_options(at.0, options, shape),
                "modelOptions" => {
                    let options = options
                        .and_then(object)
                        .and_then(|found| property(found, "schemaOptions"));
                    self.class_options(at.0, options, shape);
                }
                "Table" => {
                    let off = options.and_then(object).and_then(|found| property(found, "timestamps"));
                    if off.is_some_and(is_false) {
                        shape.timestamps.clear();
                    }
                }
                "plugin" => shape.open_all = true,
                _ => {}
            }
        }
        for element in &class.body.body {
            match element {
                ClassElement::PropertyDefinition(found) if !found.r#static => self.class_field(at.0, found, shape),
                ClassElement::MethodDefinition(method) if !method.r#static => {
                    let Some(name) = crate::typescript::row_changes::values::syntax::key(&method.key) else {
                        continue;
                    };
                    let accessor = matches!(method.kind, MethodDefinitionKind::Get | MethodDefinitionKind::Set);
                    if accessor {
                        shape.fields.entry(name.to_string()).or_insert(Field::Virtual);
                    }
                    if name == "toJSON" {
                        let body = (at.0, method.value.node_id.get());
                        shape.all_unsent |= !self.removed(body, None, &mut shape.unsent);
                    }
                }
                _ => {}
            }
        }
    }

    fn class_options(&mut self, file: usize, options: Option<&'a Expression<'a>>, shape: &mut Shape) {
        let Some(options) = options.and_then(object) else {
            return;
        };
        if let Some(value) = property(options, "timestamps") {
            shape.timestamps = timestamps(value);
        }
        if let Some(value) = property(options, "strict") {
            shape.loose = is_false(value) || string(value).is_some();
        }
        shape.no_version |= property(options, "versionKey").is_some_and(is_false);
        if let Some(value) = property(options, "toJSON") {
            self.transform(file, value, shape);
        }
    }

    fn class_field(&mut self, file: usize, found: &'a PropertyDefinition<'a>, shape: &mut Shape) {
        let Some(name) = crate::typescript::row_changes::values::syntax::key(&found.key) else {
            return;
        };
        for (kind, arguments) in decorator(&found.decorators) {
            let options = arguments.first().and_then(|argument| argument.as_expression());
            let many = MANY.contains(&kind);
            if many || ONE.contains(&kind) {
                let target = options.and_then(|options| self.thunk(file, options));
                if let Some(model) = target {
                    shape
                        .fields
                        .insert(name.to_string(), Field::Association { model, many });
                } else {
                    shape.fields.insert(name.to_string(), Field::Virtual);
                }
                return;
            }
            if !COLUMNS.contains(&kind) {
                continue;
            }
            shape.columns_known = true;
            let options = options.map(bare);
            if let Some(given) = options.and_then(object)
                && property(given, "select").is_some_and(is_false)
            {
                shape.unselected.insert(name.to_string());
            }
            if let Some(given) = options.and_then(object) {
                shape.no_id |= name != "id" && property(given, "primaryKey").is_some_and(is_true);
                if property(given, "get").is_some() {
                    shape.unsent.insert(name.to_string());
                }
            }
            shape.no_id |= kind == "PrimaryKey" && name != "id";
            let annotation = found
                .type_annotation
                .as_ref()
                .map(|annotation| &annotation.type_annotation);
            let field = match options {
                Some(Expression::ArrayExpression(_)) => Field::List(Box::new(Field::Free)),
                Some(Expression::ObjectExpression(given)) if property(given, "type").is_some() => {
                    let given = property(given, "type");
                    let simple = given.is_some_and(
                        |given| matches!(bare(given), Expression::Identifier(name) if name.name != "Object"),
                    );
                    if simple && is_primitive(annotation) {
                        Field::Leaf
                    } else {
                        Field::Free
                    }
                }
                _ if is_primitive(annotation) => Field::Leaf,
                _ => Field::Free,
            };
            shape.fields.insert(name.to_string(), field);
            return;
        }
    }

    /// The model that `() => Post` names.
    fn thunk(&mut self, file: usize, value: &'a Expression<'a>) -> Option<usize> {
        let Expression::ArrowFunctionExpression(arrow) = bare(value) else {
            return None;
        };
        let body = arrow.get_expression()?;
        match self.eval(file, body) {
            Value::Class(at) => Some(self.class_model(at, Library::Sequelize, false)),
            _ => None,
        }
    }
}
