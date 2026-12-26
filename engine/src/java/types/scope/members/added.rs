//! The members javac adds to a class: default constructors, the methods of an enum and those of a record.
use super::parts::{access, constructor, plain, valueless, when};
use crate::engine::source::{Up, children};
use crate::java::fields::Fields;
use crate::java::helpers::parameter_name;
use crate::java::types::deprecation;
use crate::java::types::model::{BoundedMember, ClassInfo, Detail, Field, Method, MethodParts, Type, flag};
use crate::java::types::scope::Resolver;
use tree_sitter::Node;

impl Resolver<'_> {
    /// The constructor javac gives a record that declares none with its components, or that declares a compact one.
    pub(super) fn add_canonical_constructor(&self, declaration: Node, info: &mut ClassInfo) {
        let (parameters, generic_parameters, varargs) = self.parameters(declaration.field("parameters"));
        let declared = |method: &Method| method.name == "<init>" && method.parameters == parameters;
        if info.methods.iter().any(declared) {
            return;
        }
        let compact = declaration
            .field("body")
            .map_or_default(children)
            .into_iter()
            .find(|member| member.kind() == "compact_constructor_declaration");
        let in_interface = declaration
            .up()
            .is_some_and(|body| body.kind() == "interface_body" || body.kind() == "annotation_type_body");
        let detail = Detail {
            access: if in_interface && compact.is_none() {
                1
            } else {
                access(compact.unwrap_or(declaration))
            },
            annotations: compact.map_or_default(|member| self.annotation_names(member)),
            kept: compact.map_or_default(|member| self.kept_annotations(member)),
            ..Default::default()
        };
        let deprecated = compact.is_some_and(|member| deprecation::annotated(self.file, member));
        info.methods.push(Method::from(MethodParts {
            generic_parameters,
            varargs,
            nullable_parameters: self.nullable_parameters(declaration),
            names: self.parameter_names(declaration),
            detail,
            flags: flag::PUBLIC | when(deprecated, flag::DEPRECATED),
            ..constructor(parameters)
        }));
    }

    /// The field and the accessor of a record component.
    pub(super) fn add_component(&self, component: Node, info: &mut ClassInfo) {
        let Some(named) = parameter_name(component) else { return };
        let Some(kind) = self.component_type(component, false) else {
            return;
        };
        let name = self.file.text_of(named).to_string();
        let generic = self.component_type(component, true).unwrap_or(kind.clone());
        if component.kind() != "spread_parameter"
            && self.is_wild(component)
            && let Some(kept) = self.wildcards().declared(component, None, true)
        {
            info.bounded_members
                .extend([None, Some(Vec::new())].map(|parameters| BoundedMember {
                    name: name.clone(),
                    parameters,
                    kind: kept.clone(),
                    formals: Vec::new(),
                }));
        }
        let nullness = self.flags(component, info.is_interface) & (flag::NULLABLE | flag::CHECK_FOR_NULL);
        info.fields.push(Field {
            is_private: true,
            guards: self.guard_exprs(component),
            flags: flag::FINAL | nullness,
            ..valueless(name.clone(), kind.erased(), generic.clone())
        });
        info.record_components
            .get_or_insert_with(Vec::new)
            .push(generic.clone());
        let accessor = plain(&name, Vec::new(), kind.erased());
        info.methods.push(Method::from(MethodParts {
            generic_returns: generic,
            flags: accessor.flags | nullness | when(deprecation::annotated(self.file, component), flag::DEPRECATED),
            detail: self.component_detail(component),
            ..accessor
        }));
    }

    fn component_detail(&self, component: Node) -> Detail {
        Detail {
            access: 1,
            guards: self.guard_exprs(component),
            annotations: if deprecation::annotated(self.file, component) {
                deprecation::marks(self.file, component)
            } else {
                Vec::new()
            },
            ..Default::default()
        }
    }

    fn component_type(&self, component: Node, keep: bool) -> Option<Type> {
        if component.kind() != "spread_parameter" {
            return self.declared(component, None, keep);
        }
        let element = children(component)
            .into_iter()
            .find_map(|child| self.written(child, keep))?;
        Some(Type::Array(Box::new(element)))
    }
}

/// The constructor javac gives a class or enum without one.
pub(super) fn add_default_constructor(info: &mut ClassInfo, access: u16) {
    if info.methods.iter().any(|method| method.name == "<init>") {
        return;
    }
    info.methods.push(Method::from(MethodParts {
        detail: Detail {
            access,
            ..Default::default()
        },
        ..constructor(Vec::new())
    }));
}

/// `values()` and `valueOf(String)`.
pub(super) fn add_enum_methods(info: &mut ClassInfo) {
    let own = Type::class(&info.name);
    let all = plain("values", Vec::new(), Type::Array(Box::new(own.clone())));
    let one = plain("valueOf", vec![Type::class("java.lang.String")], own);
    info.methods.extend([all, one].map(|parts| {
        Method::from(MethodParts {
            is_static: true,
            ..parts
        })
    }));
}
