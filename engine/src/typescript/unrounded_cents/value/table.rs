use super::Values;
use crate::typescript::unrounded_cents::flow::callee;
use crate::typescript::unrounded_cents::known::data::{Data, data};
use oxc_ast::AstKind;
use oxc_ast::ast::{Expression, IdentifierReference};
use oxc_span::GetSpan;

const ITEMS: [&str; 7] = ["map", "flatMap", "forEach", "find", "filter", "some", "every"];
const DEPTH: usize = 4;

impl<'b> Values<'_, 'b> {
    pub fn numbers(&self, expression: &'b Expression<'b>) -> Option<Vec<f64>> {
        let found = self.table(expression, 0).filter(|_| !self.is_written_to(expression))?;
        let numbers: Option<Vec<f64>> = found.iter().map(number).collect();
        numbers.filter(|all| !all.is_empty())
    }

    fn is_written_to(&self, expression: &Expression) -> bool {
        let written = self.nodes.text(expression.span());
        self.nodes.semantic.nodes().iter().any(|node| match node.kind() {
            AstKind::AssignmentExpression(found) => self.nodes.text(found.left.span()) == written,
            AstKind::UpdateExpression(found) => self.nodes.text(found.argument.span()) == written,
            _ => false,
        })
    }

    pub fn numbers_of(&self, name: &'b IdentifierReference<'b>) -> Option<Vec<f64>> {
        let found = self.named_table(name, 0)?;
        let numbers: Option<Vec<f64>> = found.iter().map(number).collect();
        numbers.filter(|all| !all.is_empty())
    }

    fn table(&self, expression: &'b Expression<'b>, depth: usize) -> Option<Vec<Data>> {
        if depth > DEPTH {
            return None;
        }
        match expression.get_inner_expression() {
            Expression::Identifier(name) => self.named_table(name, depth),
            Expression::StaticMemberExpression(member) => {
                let owners = self.table(&member.object, depth + 1)?;
                fields(owners, Some(member.property.name.as_str()))
            }
            Expression::ComputedMemberExpression(member) => {
                let owners = self.table(&member.object, depth + 1)?;
                fields(owners, None)
            }
            Expression::CallExpression(call) => {
                let Expression::StaticMemberExpression(member) = &call.callee else { return None };
                if member.property.name != "find" {
                    return None;
                }
                fields(self.table(&member.object, depth + 1)?, None)
            }
            Expression::ArrayExpression(_) => Some(vec![data(expression)]),
            _ => None,
        }
    }

    fn named_table(&self, name: &'b IdentifierReference<'b>, depth: usize) -> Option<Vec<Data>> {
        if let Some(initial) = self.nodes.initializer(name) {
            let written = data(initial);
            return match written {
                Data::Other => self.table(initial, depth + 1),
                _ => Some(vec![written]),
            };
        }
        let Some(symbol) = self.nodes.symbol(name) else {
            return self.known.constant(name.name.as_str()).map(|found| vec![found.clone()]);
        };
        if !matches!(self.nodes.declaration(symbol), AstKind::FormalParameter(_)) {
            return self.known.constant(name.name.as_str()).map(|found| vec![found.clone()]);
        }
        let declaration = self.nodes.semantic.scoping().symbol_declaration(symbol);
        let function = self.nodes.function(declaration)?;
        let (_, AstKind::CallExpression(call)) = self.nodes.above(function) else { return None };
        let Expression::StaticMemberExpression(member) = &call.callee else { return None };
        if !callee(&call.callee).is_some_and(|(_, method)| ITEMS.contains(&method)) {
            return None;
        }
        fields(self.table(&member.object, depth + 1)?, None)
    }
}

fn number(found: &Data) -> Option<f64> {
    match found {
        Data::Number(number) => Some(*number),
        _ => None,
    }
}

fn fields(owners: Vec<Data>, key: Option<&str>) -> Option<Vec<Data>> {
    let mut found = Vec::new();
    for owner in owners {
        match (owner, key) {
            (Data::List(items), None) => found.extend(items),
            (Data::Object(entries), None) => found.extend(entries.into_iter().map(|(_, value)| value)),
            (Data::Object(entries), Some(key)) => {
                found.push(entries.into_iter().find(|(name, _)| name == key)?.1);
            }
            _ => return None,
        }
    }
    Some(found)
}
