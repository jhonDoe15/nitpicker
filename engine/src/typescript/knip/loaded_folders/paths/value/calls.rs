//! What a call answers with: of `path`, `fs`, a glob library, a method of a list or a text, or a function of the
//! module.
use super::super::module::{Function, is_named};
use super::super::pattern::kept_data_ending;
use super::super::shape::{is_true, listed, option};
use super::super::text::{Tail, Text};
use super::many::{both, each, unknown};
use super::state::Part;
use super::{PATH_MODULES, Reader, Texts};
use oxc_ast::ast::{Argument, CallExpression, ClassElement, Expression, StaticMemberExpression};

pub(super) const READ_FOLDER: [&str; 2] = ["readdir", "readdirSync"];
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
pub(super) const SAME_ENTRIES: [&str; 11] = [
    "filter",
    "sort",
    "toSorted",
    "reverse",
    "toReversed",
    "slice",
    "flat",
    "toString",
    "values",
    "at",
    "splice",
];
const SAME_FOLDER: [&str; 5] = ["replace", "replaceAll", "trim", "normalize", "concat"];

impl<'b> Reader<'_, 'b> {
    fn joined(&self, call: &'b CallExpression<'b>, is_resolve: bool, depth: usize) -> Texts {
        let parts = call.arguments.iter().map(|argument| {
            argument
                .as_expression()
                .map_or_else(|| vec![Text::unknown_path()], |part| self.read(part, depth + 1))
        });
        let found = parts.fold(vec![Text::fixed("")], |found, part| {
            each(found, &part, |one, other| one.joined(other, is_resolve))
        });
        if !is_resolve {
            return found;
        }
        let whole = |text: Text| {
            if text.is_absolute() || (text.fixed.is_empty() && text.tail != Tail::None) {
                text
            } else {
                Text::process_folder(self.root).joined(text, false)
            }
        };
        found.into_iter().map(whole).collect()
    }

    pub(super) fn call(&self, call: &'b CallExpression<'b>, depth: usize) -> Texts {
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
                name if READ_FOLDER.contains(&name) => vec![listed(call)],
                _ => match self
                    .module
                    .symbol(callee)
                    .and_then(|symbol| self.module.function_of(symbol))
                {
                    Some(function) => self.answered(function, call, depth),
                    None => unknown(),
                },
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
        if let Some(function) = self.own_method(&member.object, &member.property.name) {
            return self.answered(function, call, depth);
        }
        let without_ending = |text: Text| Text {
            end: String::new(),
            ..text
        };
        match (owner, member.property.name.as_str()) {
            ("process", "cwd") => vec![Text::process_folder(self.root)],
            ("Promise", "all" | "allSettled") | ("Array", "from") | ("url", "fileURLToPath" | "pathToFileURL") => {
                first.map_or_else(unknown, |first| self.read(first, depth + 1))
            }
            ("Object", name @ ("keys" | "values")) => self.listed_table(call, name, depth),
            ("Object", "freeze") => first.map_or_else(unknown, |first| self.read(first, depth + 1)),
            (_, name) if READ_FOLDER.contains(&name) => vec![listed(call)],
            (_, "map" | "flatMap") => first.map_or_else(unknown, |callback| self.mapped(callback, object, depth)),
            (_, "filter") => {
                let ending = first
                    .and_then(Function::written)
                    .and_then(|kept| kept_data_ending(self.module, kept));
                let kept = |text: Text| match &ending {
                    Some(end) if text.tail != Tail::None => Text {
                        end: end.clone(),
                        ..text
                    },
                    _ => text,
                };
                object().into_iter().map(kept).collect()
            }
            (_, "slice") => object().into_iter().map(without_ending).collect(),
            (_, name) if SAME_ENTRIES.contains(&name) => object(),
            (_, name) if SAME_FOLDER.contains(&name) => object()
                .into_iter()
                .map(|text| {
                    if text.tail == Tail::None {
                        Text::unknown_path()
                    } else {
                        Text {
                            end: String::new(),
                            ..text
                        }
                    }
                })
                .collect(),
            _ => unknown(),
        }
    }

    /// The files of a glob call, below its `cwd` when it answers with whole paths.
    fn globbed(&self, call: &'b CallExpression<'b>, patterns: Texts, depth: usize) -> Texts {
        let found: Texts = patterns.into_iter().flat_map(Text::matches).collect();
        if !option(call, "absolute").is_some_and(is_true) {
            return found;
        }
        let from = option(call, "cwd").map(|folder| self.read(folder, depth + 1));
        each(
            from.unwrap_or_else(|| vec![Text::process_folder(self.root)]),
            &found,
            |one, other| one.joined(other, true),
        )
    }

    /// What the callback of `map` makes of the entries.
    fn mapped(&self, callback: &'b Expression<'b>, entries: impl Fn() -> Texts, depth: usize) -> Texts {
        if let Some(function) = Function::written(callback) {
            return self.answer(function, depth);
        }
        let Expression::Identifier(name) = callback.get_inner_expression() else {
            return unknown();
        };
        let named = self
            .module
            .symbol(name)
            .and_then(|symbol| self.module.function_of(symbol));
        let Some(function) = named else {
            return unknown();
        };
        let entries = entries();
        self.replaced(function, depth, |index, key| {
            if index == 0 && key.is_none() {
                entries.clone()
            } else {
                unknown()
            }
        })
    }

    /// The texts that a function of the module answers with, whatever its parameters are. One that calls itself for the
    /// folders below answers with their files too.
    fn answer(&self, function: Function<'b>, depth: usize) -> Texts {
        self.state.settled(Part::Function(function.start()), || {
            let answers = self
                .module
                .answers(function)
                .into_iter()
                .map(|value| self.read(value, depth + 1));
            let found = answers.reduce(both).unwrap_or_else(unknown);
            if !self.module.calls_itself(function) {
                return found;
            }
            let is_own = |text: &Text| {
                text.start
                    .as_ref()
                    .is_some_and(|slot| slot.function == function.start())
            };
            let deeper = |text: Text| match text.tail {
                Tail::Name if is_own(&text) => Text {
                    tail: Tail::Deep,
                    ..text
                },
                _ => text,
            };
            found.into_iter().map(deeper).collect()
        })
    }

    fn replaced(&self, function: Function<'b>, depth: usize, given: impl Fn(usize, Option<&str>) -> Texts) -> Texts {
        let whole = |text: Text| match &text.start {
            Some(slot) if slot.function == function.start() => each(
                vec![text.clone()],
                &given(slot.index, slot.key.as_deref()),
                |text, given| text.with(&given),
            ),
            _ => vec![text],
        };
        self.answer(function, depth)
            .into_iter()
            .map(whole)
            .reduce(both)
            .unwrap_or_default()
    }

    /// What a call of a function of the module answers with.
    fn answered(&self, function: Function<'b>, call: &'b CallExpression<'b>, depth: usize) -> Texts {
        self.replaced(function, depth, |index, key| {
            let argument = call.arguments.get(index).and_then(Argument::as_expression);
            argument.map_or_else(unknown, |argument| self.argument(argument, key, depth))
        })
    }

    /// The method that `this.name(..)` calls.
    fn own_method(&self, owner: &'b Expression<'b>, name: &str) -> Option<Function<'b>> {
        let Expression::ThisExpression(this) = owner.get_inner_expression() else {
            return None;
        };
        self.module
            .class_around(this.node_id.get())?
            .body
            .body
            .iter()
            .find_map(|element| match element {
                ClassElement::MethodDefinition(method) if is_named(&method.key, name) => {
                    Some(Function::Plain(&method.value))
                }
                _ => None,
            })
    }
}
