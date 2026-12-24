//! What a path expression may be. A list stands for its entries, so a value is every text that the expression, or one
//! entry of it, can be.
use super::module::{Function, Module, key_name};
use super::shape::{is_true, listed, option, property, returned};
use super::text::{Slot, Tail, Text};
use oxc_ast::AstKind;
use oxc_ast::ast::{
    Argument, BindingPattern, CallExpression, ChainElement, Expression, FormalParameter, StaticMemberExpression,
};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::GetSpan;
use oxc_syntax::operator::BinaryOperator;
use std::path::Path;

const MAX_DEPTH: usize = 24;
const MAX_TEXTS: usize = 8;
const PATH_MODULES: [&str; 6] = ["path", "node:path", "path/posix", "node:path/posix", "pathe", "upath"];
const GLOB_MODULES: [&str; 10] = [
    "glob",
    "fast-glob",
    "globby",
    "tinyglobby",
    "fs",
    "node:fs",
    "fs/promises",
    "node:fs/promises",
    "fs-extra",
    "graceful-fs",
];
const GLOB_CALLS: [&str; 7] = ["glob", "globSync", "sync", "default", "*", "globby", "globbySync"];
const SAME_ENTRIES: [&str; 11] =
    ["filter", "sort", "toSorted", "reverse", "toReversed", "slice", "flat", "toString", "values", "at", "splice"];
const SAME_FOLDER: [&str; 5] = ["replace", "replaceAll", "trim", "normalize", "concat"];
const PER_ENTRY: [&str; 9] = ["map", "forEach", "flatMap", "filter", "some", "every", "find", "then", "reduce"];

pub type Texts = Vec<Text>;

pub struct Reader<'m, 'b> {
    pub module: &'m Module<'b>,
    pub root: &'m Path,
}

fn unknown() -> Texts {
    vec![Text::unknown()]
}

fn each(left: Texts, right: &Texts, combine: impl Fn(Text, Text) -> Text) -> Texts {
    let pairs = left.iter().flat_map(|one| right.iter().map(|other| combine(one.clone(), other.clone())));
    pairs.take(MAX_TEXTS).collect()
}

fn both(mut left: Texts, right: Texts) -> Texts {
    left.extend(right);
    left.truncate(MAX_TEXTS);
    left
}

impl<'b> Reader<'_, 'b> {
    pub fn texts(&self, expression: &'b Expression<'b>) -> Texts {
        self.read(expression, 0)
    }

    fn read(&self, expression: &'b Expression<'b>, depth: usize) -> Texts {
        if depth > MAX_DEPTH {
            return unknown();
        }
        let next = |inner: &'b Expression<'b>| self.read(inner, depth + 1);
        match expression.get_inner_expression() {
            Expression::StringLiteral(literal) => {
                literal.value.as_str().map_or_else(unknown, |text| vec![Text::fixed(text)])
            }
            Expression::TemplateLiteral(template) => {
                let quasi = |at: usize| {
                    let cooked = template.quasis.get(at).and_then(|quasi| quasi.value.cooked.as_ref()?.as_str());
                    vec![Text::fixed(cooked.unwrap_or_default())]
                };
                template.expressions.iter().enumerate().fold(quasi(0), |found, (at, inner)| {
                    each(each(found, &next(inner), Text::then), &quasi(at + 1), Text::then)
                })
            }
            Expression::BinaryExpression(sum) if sum.operator == BinaryOperator::Addition => {
                each(next(&sum.left), &next(&sum.right), Text::then)
            }
            Expression::Identifier(name) => match self.module.symbol(name) {
                Some(symbol) => self.bound(symbol, depth + 1),
                None => match name.name.as_str() {
                    "__dirname" => vec![self.own_file().folder(false)],
                    "__filename" => vec![self.own_file()],
                    _ => unknown(),
                },
            },
            Expression::StaticMemberExpression(member) => self.member(member, depth),
            Expression::ChainExpression(chain) => match &chain.expression {
                ChainElement::CallExpression(call) => self.call(call, depth),
                ChainElement::StaticMemberExpression(member) => self.member(member, depth),
                _ => unknown(),
            },
            Expression::CallExpression(call) => self.call(call, depth),
            Expression::NewExpression(new) => {
                let arguments: Vec<&'b Expression<'b>> =
                    new.arguments.iter().filter_map(Argument::as_expression).collect();
                let is_url = matches!(&new.callee, Expression::Identifier(callee) if callee.name == "URL");
                match arguments.as_slice() {
                    [relative, base] if is_url => each(next(relative), &next(base), Text::from_base),
                    [whole] if is_url => next(whole),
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
        match member.object.get_inner_expression() {
            Expression::ImportMeta(_) => match name {
                "url" | "filename" => vec![self.own_file()],
                "dirname" => vec![self.own_file().folder(false)],
                _ => unknown(),
            },
            object if matches!(name, "href" | "pathname") => self.read(object, depth + 1),
            Expression::Identifier(owner) => match self.module.initializer(owner).map(Expression::get_inner_expression)
            {
                Some(Expression::ObjectExpression(fields)) => {
                    property(fields, name).map_or_else(unknown, |value| self.read(value, depth + 1))
                }
                _ => unknown(),
            },
            _ => unknown(),
        }
    }

    fn joined(&self, call: &'b CallExpression<'b>, is_resolve: bool, depth: usize) -> Texts {
        let parts = call.arguments.iter().map(|argument| {
            argument.as_expression().map_or_else(|| vec![Text::unknown_path()], |part| self.read(part, depth + 1))
        });
        let found = parts
            .fold(vec![Text::fixed("")], |found, part| each(found, &part, |one, other| one.joined(other, is_resolve)));
        if !is_resolve {
            return found;
        }
        let whole = |text: Text| match text.is_absolute() || (text.fixed.is_empty() && text.tail != Tail::None) {
            true => text,
            false => Text::process_folder(self.root).joined(text, false),
        };
        found.into_iter().map(whole).collect()
    }

    fn call(&self, call: &'b CallExpression<'b>, depth: usize) -> Texts {
        let first = call.arguments.first().and_then(Argument::as_expression);
        let of_first = || first.map_or_else(unknown, |first| self.read(first, depth + 1));
        let library = self.module.library_call(&call.callee);
        if let Some((source, name)) = &library {
            if PATH_MODULES.contains(&source.as_str()) {
                return match name.as_str() {
                    "join" | "resolve" => self.joined(call, name == "resolve", depth),
                    "dirname" => of_first().into_iter().map(|text| text.folder(false)).collect(),
                    "normalize" | "toNamespacedPath" => of_first(),
                    _ => unknown(),
                };
            }
            if GLOB_MODULES.contains(&source.as_str()) && GLOB_CALLS.contains(&name.as_str()) {
                return self.globbed(call, of_first(), depth);
            }
        }
        match call.callee.get_inner_expression() {
            Expression::Identifier(callee) => match callee.name.as_str() {
                "fileURLToPath" | "pathToFileURL" | "String" | "decodeURI" => of_first(),
                "readdirSync" | "readdir" => vec![listed(call)],
                _ => unknown(),
            },
            Expression::StaticMemberExpression(member) => self.method(call, member, depth),
            _ => unknown(),
        }
    }

    fn method(&self, call: &'b CallExpression<'b>, member: &'b StaticMemberExpression<'b>, depth: usize) -> Texts {
        let first = call.arguments.first().and_then(Argument::as_expression);
        let object = || self.read(&member.object, depth + 1);
        let owner = match member.object.get_inner_expression() {
            Expression::Identifier(owner) => owner.name.as_str(),
            _ => "",
        };
        match (owner, member.property.name.as_str()) {
            ("process", "cwd") => vec![Text::process_folder(self.root)],
            ("Promise", "all" | "allSettled") | ("Array", "from") | ("url", "fileURLToPath" | "pathToFileURL") => {
                first.map_or_else(unknown, |first| self.read(first, depth + 1))
            }
            (_, "readdir" | "readdirSync") => vec![listed(call)],
            (_, "map" | "flatMap") => first
                .and_then(Function::written)
                .and_then(returned)
                .map_or_else(unknown, |value| self.read(value, depth + 1)),
            (_, name) if SAME_ENTRIES.contains(&name) => object(),
            (_, name) if SAME_FOLDER.contains(&name) => object()
                .into_iter()
                .map(|text| if text.tail == Tail::None { Text::unknown_path() } else { text })
                .collect(),
            _ => unknown(),
        }
    }

    /// The files of a glob call, below its `cwd` when it answers with whole paths.
    fn globbed(&self, call: &'b CallExpression<'b>, patterns: Texts, depth: usize) -> Texts {
        let found: Texts = patterns.into_iter().map(Text::matches).collect();
        if !option(call, "absolute").is_some_and(is_true) {
            return found;
        }
        let from = option(call, "cwd").map(|folder| self.read(folder, depth + 1));
        each(from.unwrap_or_else(|| vec![Text::process_folder(self.root)]), &found, |one, other| {
            one.joined(other, true)
        })
    }

    /// What a name of the module holds.
    fn bound(&self, symbol: SymbolId, depth: usize) -> Texts {
        let Some(assigned) = self.module.assignments(symbol) else { return unknown() };
        let id = self.module.semantic.scoping().symbol_declaration(symbol);
        match self.module.kind(id) {
            AstKind::VariableDeclarator(declarator) => {
                if !matches!(declarator.id, BindingPattern::BindingIdentifier(_)) {
                    return unknown();
                }
                let declared = match self.module.kind(self.module.parent(self.module.parent(id))) {
                    AstKind::ForOfStatement(each) => Some(&each.right),
                    _ => declarator.init.as_ref(),
                };
                let values = declared.into_iter().chain(assigned);
                values.map(|value| self.read(value, depth)).reduce(both).unwrap_or_else(unknown)
            }
            AstKind::FormalParameter(parameter) if assigned.is_empty() => self.parameter(id, parameter, symbol, depth),
            _ => unknown(),
        }
    }

    fn parameter(&self, id: NodeId, parameter: &'b FormalParameter<'b>, symbol: SymbolId, depth: usize) -> Texts {
        let Some(above) = self.module.function(id) else { return unknown() };
        let Some(function) = Function::of(self.module.kind(above)) else { return unknown() };
        let Some(index) = function.params().items.iter().position(|item| item.span == parameter.span) else {
            return unknown();
        };
        let is_plain = matches!(parameter.pattern, BindingPattern::BindingIdentifier(_));
        if let Some(entries) = self.entries(above, index) {
            return if is_plain { self.read(entries, depth) } else { unknown() };
        }
        let key = match &parameter.pattern {
            BindingPattern::BindingIdentifier(_) => None,
            BindingPattern::ObjectPattern(pattern) => {
                let property = pattern.properties.iter().find(|property| {
                    property.value.get_binding_identifier().is_some_and(|bound| bound.symbol_id.get() == Some(symbol))
                });
                match property.and_then(|property| key_name(&property.key)) {
                    Some(key) => Some(key),
                    None => return unknown(),
                }
            }
            _ => return unknown(),
        };
        let given = vec![Text::given(Slot { function: function.start(), index, key })];
        match parameter.initializer.as_ref().filter(|_| is_plain) {
            Some(default) => both(given, self.read(default, depth)),
            None => given,
        }
    }

    /// The list whose entries a callback gets in turn.
    fn entries(&self, function: NodeId, index: usize) -> Option<&'b Expression<'b>> {
        let (_, AstKind::CallExpression(call)) = self.module.above(function) else { return None };
        let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else { return None };
        let name = member.property.name.as_str();
        let is_callback = call.arguments.first()?.span().contains_inclusive(self.module.kind(function).span());
        let position = usize::from(name == "reduce");
        (is_callback && PER_ENTRY.contains(&name) && index == position).then_some(&member.object)
    }
}
