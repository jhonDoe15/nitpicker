//! What form libraries and uncontrolled inputs read once, and how a component tells them the new values.
use super::derive::Sources;
use super::{Copy, Kind, callee_name, declarators};
use crate::typescript::row_fetches::find::Module;
use crate::typescript::support::nodes::Nodes;
use oxc_ast::AstKind;
use oxc_ast::ast::{
    Argument, Expression, JSXAttribute, JSXAttributeItem, JSXAttributeValue, JSXElementName, JSXMemberExpressionObject,
    JSXOpeningElement, ObjectExpression, ObjectPropertyKind, Statement,
};
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};

/// Calls that hand a form the values of another record.
const FOLLOWS: [&str; 6] = [
    "reset",
    "setValue",
    "setValues",
    "setFieldsValue",
    "resetFields",
    "resetForm",
];
const INPUTS: [&str; 3] = ["input", "select", "textarea"];
const LOCAL: [&str; 3] = [".", "@/", "~/"];

pub struct Forms<'n, 'b> {
    pub module: Module<'b, 'b>,
    pub nodes: &'n Nodes<'b>,
    pub sources: &'n Sources<'n, 'b>,
    pub body: Span,
}

fn property<'b>(object: &'b ObjectExpression<'b>, name: &str) -> Option<&'b Expression<'b>> {
    object.properties.iter().find_map(|property| match property {
        ObjectPropertyKind::ObjectProperty(property) => {
            let named = property.key.static_name().is_some_and(|key| key == name);
            named.then_some(&property.value)
        }
        ObjectPropertyKind::SpreadProperty(_) => None,
    })
}

pub fn attribute<'b>(element: &'b JSXOpeningElement<'b>, name: &str) -> Option<&'b JSXAttribute<'b>> {
    element.attributes.iter().find_map(|attribute| match attribute {
        JSXAttributeItem::Attribute(found) => (found.name.get_identifier().name == name).then_some(&**found),
        JSXAttributeItem::SpreadAttribute(_) => None,
    })
}

pub fn value_of<'b>(attribute: &'b JSXAttribute<'b>) -> Option<&'b Expression<'b>> {
    match attribute.value.as_ref()? {
        JSXAttributeValue::ExpressionContainer(container) => container.expression.as_expression(),
        _ => None,
    }
}

/// The name a tag starts with: `Form` of `Form.Item`.
pub fn root_name<'b>(name: &'b JSXElementName<'b>) -> Option<&'b str> {
    match name {
        JSXElementName::Identifier(name) => Some(name.name.as_str()),
        JSXElementName::IdentifierReference(name) => Some(name.name.as_str()),
        JSXElementName::MemberExpression(member) => {
            let mut object = &member.object;
            loop {
                match object {
                    JSXMemberExpressionObject::IdentifierReference(name) => return Some(name.name.as_str()),
                    JSXMemberExpressionObject::MemberExpression(member) => object = &member.object,
                    JSXMemberExpressionObject::ThisExpression(_) => return None,
                }
            }
        }
        _ => None,
    }
}

impl<'b> Forms<'_, 'b> {
    fn imported(&self, name: &str) -> Option<(&'b str, &'b str)> {
        self.module.import(name)
    }

    /// A project file declares it, so what it does with a starting value is not a form library's.
    fn is_package(&self, source: &str) -> bool {
        !LOCAL.iter().any(|sign| source.starts_with(sign))
    }

    /// A call somewhere in the component hands the form what the prop says now.
    fn follows(&self, prop: &str, ant: bool) -> bool {
        self.nodes.within(self.body).any(|(id, kind)| {
            let AstKind::CallExpression(call) = kind else {
                return false;
            };
            let Some(name) = callee_name(call).filter(|name| FOLLOWS.contains(name)) else {
                return false;
            };
            if once(self.nodes, id) {
                return false;
            }
            ant && name == "resetFields"
                || call
                    .arguments
                    .iter()
                    .any(|argument| self.sources.reads(argument.span(), prop))
        })
    }

    fn copy(&self, derived: Option<String>, kind: Kind, label: &str, at: Span) -> Option<Copy> {
        let prop = derived?;
        let ant = matches!(kind, Kind::Ant | Kind::AntField);
        let followed = kind != Kind::Input && self.follows(&prop, ant);
        (!followed).then(|| Copy {
            prop,
            label: label.to_string(),
            kind,
            at,
            through: None,
            state: None,
        })
    }

    fn derived(&self, expression: &Expression<'b>) -> Option<String> {
        self.sources.of_expression(expression).map(|found| found.prop)
    }

    /// `useForm`, `useFormik` of a known library.
    fn hooked(&self, call: &'b oxc_ast::ast::CallExpression<'b>) -> Option<Copy> {
        let Expression::Identifier(callee) = call.callee.get_inner_expression() else {
            return None;
        };
        let (source, exported) = self.imported(callee.name.as_str())?;
        let (kind, start, follow) = match (source, exported) {
            ("react-hook-form", "useForm") => (Kind::HookForm, "defaultValues", "values"),
            ("formik", "useFormik") => (Kind::Formik, "initialValues", "enableReinitialize"),
            ("@mantine/form", "useForm") => (Kind::Mantine, "initialValues", ""),
            _ => return None,
        };
        let Some(Expression::ObjectExpression(options)) = call
            .arguments
            .first()
            .and_then(Argument::as_expression)
            .map(Expression::get_inner_expression)
        else {
            return None;
        };
        if property(options, follow).is_some() {
            return None;
        }
        let derived = property(options, start).and_then(|values| self.derived(values));
        self.copy(derived, kind, callee.name.as_str(), call.span)
    }

    /// `<Formik>`, `<Form>` of Ant Design, `<Form.Item initialValue>` and inputs with a starting value.
    fn drawn(&self, element: &'b JSXOpeningElement<'b>) -> Option<Copy> {
        let tag = self.nodes.text(element.name.span());
        let root = root_name(&element.name)?;
        let from = self.imported(root);
        let start = |name: &str| {
            attribute(element, name)
                .and_then(value_of)
                .and_then(|of| self.derived(of))
        };
        match from {
            Some(("formik", "Formik")) if tag == root => {
                let renewed = attribute(element, "enableReinitialize").is_some();
                (!renewed)
                    .then(|| self.copy(start("initialValues"), Kind::Formik, tag, element.span))
                    .flatten()
            }
            Some(("antd", "Form")) if tag == root => self.copy(start("initialValues"), Kind::Ant, tag, element.span),
            Some(("antd", "Form")) => self.copy(start("initialValue"), Kind::AntField, tag, element.span),
            _ => self.input(element, tag, from.map(|(source, _)| source)),
        }
    }

    fn input(&self, element: &'b JSXOpeningElement<'b>, tag: &str, source: Option<&str>) -> Option<Copy> {
        let native = INPUTS.contains(&tag);
        let package = source.is_some_and(|source| self.is_package(source)) && attribute(element, "name").is_some();
        let hidden = attribute(element, "type")
            .and_then(|found| found.value.as_ref())
            .is_some_and(|value| matches!(value, JSXAttributeValue::StringLiteral(text) if text.value == "hidden"));
        if !(native || package) || hidden || attribute(element, "value").is_some() {
            return None;
        }
        let derived = ["defaultValue", "defaultChecked"].iter().find_map(|name| {
            attribute(element, name)
                .and_then(value_of)
                .and_then(|of| self.derived(of))
        });
        self.copy(derived, Kind::Input, tag, element.span)
    }

    pub fn copies(&self, statements: &'b [Statement<'b>]) -> Vec<Copy> {
        let mut copies: Vec<Copy> = declarators(statements)
            .filter_map(|declarator| match declarator.init.as_ref()?.get_inner_expression() {
                Expression::CallExpression(call) => self.hooked(call),
                _ => None,
            })
            .collect();
        copies.extend(self.nodes.within(self.body).filter_map(|(_, kind)| match kind {
            AstKind::JSXOpeningElement(element) => self.drawn(element),
            _ => None,
        }));
        copies
    }
}

/// The node is in an effect that runs once, so it says nothing about the values that come later.
pub fn once(nodes: &Nodes, id: NodeId) -> bool {
    nodes.semantic.nodes().ancestor_kinds(id).any(|above| match above {
        AstKind::CallExpression(call) => {
            callee_name(call).is_some_and(|name| name == "useEffect" || name == "useLayoutEffect")
                && matches!(call.arguments.get(1), Some(Argument::ArrayExpression(list)) if list.elements.is_empty())
        }
        _ => false,
    })
}
