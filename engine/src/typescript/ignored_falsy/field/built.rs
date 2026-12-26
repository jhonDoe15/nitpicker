use super::shapes::{Shape, Shapes};
use oxc_ast::ast::{Argument, Class, Expression, TSInterfaceDeclaration, TSType, TSTypeName};

pub const UNREAD: &str = "*";
const KEEPING: [&str; 7] = [
    "Partial",
    "Required",
    "Readonly",
    "Pick",
    "Omit",
    "NonNullable",
    "Awaited",
];
const MAPPED: [&str; 4] = ["PartialType", "PickType", "OmitType", "IntersectionType"];
const CHAINED: [&str; 8] = [
    "partial",
    "required",
    "extend",
    "merge",
    "omit",
    "pick",
    "strict",
    "deepPartial",
];

pub fn referred<'b>(found: &'b TSType<'b>) -> Option<&'b str> {
    let TSType::TSTypeReference(reference) = found else {
        return None;
    };
    let TSTypeName::IdentifierReference(name) = &reference.type_name else {
        return None;
    };
    if !KEEPING.contains(&name.name.as_str()) {
        return Some(name.name.as_str());
    }
    referred(reference.type_arguments.as_ref()?.params.first()?)
}

fn mapped<'b>(expression: &'b Expression<'b>, into: &mut Vec<&'b str>) {
    match expression.without_parentheses() {
        Expression::Identifier(name) => into.push(name.name.as_str()),
        Expression::CallExpression(call) => match &call.callee {
            Expression::Identifier(name) if MAPPED.contains(&name.name.as_str()) => {
                let wanted = if name.name == "IntersectionType" {
                    call.arguments.len()
                } else {
                    1
                };
                for argument in call.arguments.iter().take(wanted).filter_map(Argument::as_expression) {
                    mapped(argument, into);
                }
            }
            _ => into.push(UNREAD),
        },
        _ => into.push(UNREAD),
    }
}

pub fn of_class<'b>(class: &'b Class<'b>) -> Vec<&'b str> {
    let mut bases = Vec::new();
    if let Some(heritage) = &class.heritage {
        mapped(&heritage.expression, &mut bases);
    }
    bases
}

pub fn of_interface<'b>(found: &'b TSInterfaceDeclaration<'b>) -> Vec<&'b str> {
    let parents = found.extends.iter().map(|heritage| match &heritage.type_name {
        TSTypeName::IdentifierReference(name) if !KEEPING.contains(&name.name.as_str()) => name.name.as_str(),
        _ => UNREAD,
    });
    parents.collect()
}

pub fn chained<'b>(expression: &'b Expression<'b>) -> Option<(&'b str, Vec<&'b Argument<'b>>)> {
    let Expression::CallExpression(call) = expression.get_inner_expression() else {
        return None;
    };
    let Expression::StaticMemberExpression(member) = &call.callee else {
        return None;
    };
    if !CHAINED.contains(&member.property.name.as_str()) {
        return None;
    }
    let added = call.arguments.iter();
    match member.object.without_parentheses() {
        Expression::Identifier(base) => Some((base.name.as_str(), added.collect())),
        inner => {
            let (base, mut before) = chained(inner)?;
            before.extend(added);
            Some((base, before))
        }
    }
}

impl Shapes {
    pub fn built(&mut self, name: &str, bases: &[&str], own: Shape) {
        if !bases.is_empty() {
            self.bases
                .insert(name.to_string(), bases.iter().map(|base| (*base).to_string()).collect());
        }
        self.named.insert(name.to_string(), own);
    }

    pub fn whole(&self, name: &str) -> Option<Shape> {
        self.merged(name, 0)
    }

    fn merged(&self, name: &str, depth: usize) -> Option<Shape> {
        let name = self.aliases.get(name).map_or(name, String::as_str);
        let mut shape = self.named.get(name)?.clone();
        for base in self.bases.get(name).into_iter().flatten() {
            let inherited = if depth < 4 { self.merged(base, depth + 1) } else { None };
            let inherited = inherited.unwrap_or_else(|| Shape::from([(UNREAD.to_string(), Default::default())]));
            for (field, decl) in inherited {
                shape.entry(field).or_insert(decl);
            }
        }
        Some(shape)
    }

    pub fn is_built(&self) -> bool {
        !self.bases.is_empty()
    }
}
