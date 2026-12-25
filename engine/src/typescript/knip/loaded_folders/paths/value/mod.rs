//! What a path expression may be. A list stands for its entries, so a value is every text that the expression, or one
//! entry of it, can be.
mod calls;
mod entries;
mod many;
mod names;
mod objects;
mod state;

use super::changes::Fields;
use super::module::Module;
use super::text::Text;
use many::{both, each, unknown};
use names::is_separator;
use oxc_ast::ast::{Argument, ChainElement, Expression, StaticMemberExpression};
use oxc_syntax::operator::BinaryOperator;
use state::State;
use std::cell::OnceCell;
use std::path::Path;

const MAX_DEPTH: usize = 24;
const PATH_MODULES: [&str; 6] = ["path", "node:path", "path/posix", "node:path/posix", "pathe", "upath"];

pub type Texts = Vec<Text>;

pub struct Reader<'m, 'b> {
    pub module: &'m Module<'b>,
    pub root: &'m Path,
    state: State,
    fields: OnceCell<Fields<'b>>,
    /// How many modules led to this one, by the constants that they import.
    modules: usize,
}

impl<'m, 'b> Reader<'m, 'b> {
    pub fn of(module: &'m Module<'b>, root: &'m Path) -> Reader<'m, 'b> {
        Reader {
            module,
            root,
            state: State::new(),
            fields: OnceCell::new(),
            modules: 0,
        }
    }

    pub fn texts(&self, expression: &'b Expression<'b>) -> Texts {
        self.state.restart();
        self.read(expression, 0)
    }

    /// The texts of an argument, or of the property `key` of the object that it is.
    pub fn given(&self, argument: &'b Expression<'b>, key: Option<&str>) -> Texts {
        self.state.restart();
        self.argument(argument, key, 0)
    }

    fn argument(&self, argument: &'b Expression<'b>, key: Option<&str>, depth: usize) -> Texts {
        match key {
            Some(key) => self.field(argument, key, depth),
            None => self.read(argument, depth + 1),
        }
    }

    fn read(&self, expression: &'b Expression<'b>, depth: usize) -> Texts {
        if depth > MAX_DEPTH || !self.state.may_read() {
            return unknown();
        }
        let next = |inner: &'b Expression<'b>| self.read(inner, depth + 1);
        match expression.get_inner_expression() {
            Expression::StringLiteral(literal) => literal
                .value
                .as_str()
                .map_or_else(unknown, |text| vec![Text::fixed(text)]),
            Expression::TemplateLiteral(template) => {
                let quasi = |at: usize| {
                    let cooked = template
                        .quasis
                        .get(at)
                        .and_then(|quasi| quasi.value.cooked.as_ref()?.as_str());
                    vec![Text::fixed(cooked.unwrap_or_default())]
                };
                template
                    .expressions
                    .iter()
                    .enumerate()
                    .fold(quasi(0), |found, (at, inner)| {
                        each(each(found, &next(inner), Text::then), &quasi(at + 1), Text::then)
                    })
            }
            Expression::BinaryExpression(sum) if sum.operator == BinaryOperator::Addition => {
                each(next(&sum.left), &next(&sum.right), Text::then)
            }
            Expression::Identifier(name) => {
                match self
                    .module
                    .symbol(name)
                    .filter(|symbol| !self.module.is_ambient(*symbol))
                {
                    Some(symbol) => self.name(symbol, depth + 1),
                    None => match name.name.as_str() {
                        "__dirname" => vec![self.own_file().folder(false)],
                        "__filename" => vec![self.own_file()],
                        _ => unknown(),
                    },
                }
            }
            Expression::StaticMemberExpression(member) => self.member(member, depth),
            Expression::ComputedMemberExpression(member) => self.picked(member, depth),
            Expression::PrivateFieldExpression(member) => {
                self.field(&member.object, &format!("#{}", member.field.name), depth)
            }
            Expression::ChainExpression(chain) => match &chain.expression {
                ChainElement::CallExpression(call) => self.call(call, depth),
                ChainElement::StaticMemberExpression(member) => self.member(member, depth),
                ChainElement::ComputedMemberExpression(member) => self.picked(member, depth),
                _ => unknown(),
            },
            Expression::CallExpression(call) => self.call(call, depth),
            Expression::NewExpression(new) => {
                let arguments: Vec<&'b Expression<'b>> =
                    new.arguments.iter().filter_map(Argument::as_expression).collect();
                let is_new = |name: &str| matches!(&new.callee, Expression::Identifier(callee) if callee.name == name);
                let is_url = is_new("URL");
                match arguments.as_slice() {
                    [relative, base] if is_url => each(next(relative), &next(base), Text::against),
                    [whole] if is_url || is_new("Set") => next(whole),
                    _ => unknown(),
                }
            }
            Expression::AwaitExpression(awaited) => next(&awaited.argument),
            Expression::ConditionalExpression(choice) => both(next(&choice.consequent), next(&choice.alternate)),
            Expression::LogicalExpression(logical) => both(next(&logical.left), next(&logical.right)),
            Expression::ArrayExpression(list) => {
                let entries = list.elements.iter().map(|entry| match entry {
                    oxc_ast::ast::ArrayExpressionElement::SpreadElement(spread) => next(&spread.argument),
                    other => other.as_expression().map_or_else(Vec::new, next),
                });
                entries.fold(Vec::new(), both)
            }
            _ => unknown(),
        }
    }

    fn own_file(&self) -> Text {
        Text::fixed(self.module.file.to_string_lossy())
    }

    fn member(&self, member: &'b StaticMemberExpression<'b>, depth: usize) -> Texts {
        let name = member.property.name.as_str();
        if name == "sep"
            && let Some(source) = self.module.library_member(member)
            && is_separator(&source, name)
        {
            return vec![Text::fixed("/")];
        }
        match member.object.get_inner_expression() {
            Expression::ImportMeta(_) => match name {
                "url" | "filename" => vec![self.own_file()],
                "dirname" => vec![self.own_file().folder(false)],
                _ => unknown(),
            },
            object if matches!(name, "href" | "pathname") => self.read(object, depth + 1),
            owner => self.field(owner, name, depth),
        }
    }
}
