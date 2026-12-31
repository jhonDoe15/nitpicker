//! `implementationsOf`: the functions that implement a bodiless member of an interface, class or type alias of
//! the project: its classes with heritage clauses, object literals typed with a type reference and functions
//! returning one. Only the files whose text can name the type are read. Test sources are left out.
mod implementers;
mod mentions;

use super::super::views::At;
use super::declarations::{function_like, nodes, resolved_symbol};
use super::test_sources::TestSources;
use crate::typescript::rules::typed::types::{Types, is_declaration_file};
use crate::typescript::types::nodes::ROOT;
use crate::typescript::types::server::Symbol;
use crate::typescript::types::tables::kind as k;
use implementers::{Implementer, implementers_in};
use mentions::Mentions;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

/// The files of the program that can hold implementations, and the names they hold.
struct Texts {
    files: Vec<String>,
    mentions: Mentions,
}

/// The files that can hold implementations, and what was read of them so far.
struct Program {
    texts: Arc<Texts>,
    read: HashMap<u32, Rc<Vec<Implementer>>>,
}

/// The implementations of the types asked about so far.
#[derive(Default)]
pub struct Implementations {
    program: Option<Program>,
    /// By the symbol of the type: the file and the handle of each, in the compiler's walk order.
    found: HashMap<u64, Rc<Vec<(String, String)>>>,
}

impl Program {
    fn of(types: &mut Types) -> Program {
        let texts = types.common(0, |types| {
            let mut files = types.program_files();
            files.retain(|file| !is_declaration_file(file) && !file.contains("/node_modules/"));
            let mentions = Mentions::of(&files, |file| crate::engine::encoding::read_typescript(file).ok());
            Texts { files, mentions }
        });
        Program {
            texts,
            read: HashMap::new(),
        }
    }

    fn implementers(&mut self, types: &mut Types, number: u32) -> Rc<Vec<Implementer>> {
        if let Some(known) = self.read.get(&number) {
            return Rc::clone(known);
        }
        let file = &self.texts.files[number as usize];
        if types.file_origin(file).external_library {
            return Rc::default();
        }
        let kept = types.session.has_table(file) || file == types.file();
        let Some(table) = types.table_of(file) else {
            return Rc::default();
        };
        let root = At {
            table,
            path: Rc::from(file.as_str()),
            index: ROOT,
        };
        let found = Rc::new(implementers_in(root));
        if !kept {
            types.session.release_table(file);
        }
        self.read.insert(number, Rc::clone(&found));
        found
    }

    /// The compiler walks all files breadth first from their roots together, so the order is by depth, then file,
    /// then place in the file's own walk.
    fn implementations(&mut self, types: &mut Types, owner: u64, name: &str) -> Vec<(String, String)> {
        let named = self.texts.mentions.of_name(name);
        let paths: Vec<String> = named
            .files
            .iter()
            .map(|number| self.texts.files[*number as usize].clone())
            .collect();
        types.file_origins_ahead(&paths);
        let mut candidates = Vec::new();
        for (number, path) in named.files.iter().zip(paths) {
            let is_open = self.texts.mentions.is_open(*number);
            for each in self.implementers(types, *number).iter() {
                if is_open || each.word.as_ref().is_some_and(|word| named.names.contains(word)) {
                    let order = (each.depth, *number, each.place);
                    candidates.push((order, path.clone(), each.name.clone(), each.node.clone()));
                }
            }
        }
        candidates.sort_by_key(|(order, ..)| *order);
        let names: Vec<String> = candidates.iter().map(|(_, _, name, _)| name.clone()).collect();
        resolve_ahead(types, &names);
        candidates
            .into_iter()
            .filter_map(|(_, path, name, node)| {
                let symbol = types.symbol_at_handle(&name);
                let symbol = types.unaliased(symbol)?;
                (symbol.id == owner).then_some((path, node))
            })
            .collect()
    }
}

fn resolve_ahead(types: &mut Types, names: &[String]) {
    for chunk in names.chunks(4096) {
        let ahead = types.session.symbols_ahead(chunk);
        types.answered(ahead.map(Some));
        let symbols: Vec<Rc<Symbol>> = chunk
            .iter()
            .filter_map(|name| types.session.known_symbol_at(name).flatten())
            .collect();
        let aliases = types.session.aliased_ahead(symbols.iter().map(|symbol| &**symbol));
        types.answered(aliases.map(Some));
    }
}

impl Implementations {
    /// What implements the type with this symbol and name. An answer that rests on a refused question is not kept.
    fn of_type(&mut self, types: &mut Types, owner: u64, name: &str) -> Rc<Vec<(String, String)>> {
        if let Some(known) = self.found.get(&owner) {
            return Rc::clone(known);
        }
        let earlier = types.refused.take();
        let program = self.program.get_or_insert_with(|| Program::of(types));
        let found = Rc::new(program.implementations(types, owner, name));
        if types.refused.is_none() {
            self.found.insert(owner, Rc::clone(&found));
        }
        types.refused = earlier.or(types.refused.take());
        found
    }
}

fn owner_name(container: &At) -> Option<At> {
    match container.kind() {
        k::INTERFACE_DECLARATION | k::CLASS_DECLARATION => container.child("name"),
        k::TYPE_LITERAL => container
            .parent()
            .filter(|alias| alias.is(k::TYPE_ALIAS_DECLARATION))
            .and_then(|alias| alias.child("name")),
        _ => None,
    }
}

fn is_bodiless(declaration: &At) -> bool {
    match declaration.kind() {
        k::METHOD_SIGNATURE | k::PROPERTY_SIGNATURE => true,
        k::METHOD_DECLARATION => declaration.child("body").is_none(),
        k::PROPERTY_DECLARATION => declaration.child("initializer").is_none(),
        _ => false,
    }
}

fn member_function(types: &mut Types, implementation: &At, name: &str) -> Option<At> {
    let object = implementation.is(k::OBJECT_LITERAL_EXPRESSION);
    let members = implementation.listed(if object { "properties" } else { "members" });
    let member = members.into_iter().find(|member| {
        member
            .child("name")
            .and_then(|named| named.identifier())
            .is_some_and(|text| text == name)
    });
    let Some(member) = member else {
        if object {
            return None;
        }
        let declarations = types.property_declarations(&implementation.handle(), name);
        return nodes(types, &declarations).iter().find_map(function_like);
    };
    if member.is(k::SHORTHAND_PROPERTY_ASSIGNMENT) {
        let symbol = types.shorthand_value_symbol(&member.handle())?;
        let declaration = At::of(types, symbol.value_declaration.as_deref()?)?;
        return function_like(&declaration);
    }
    function_like(&member)
}

/// `implementationsOf` of a declaration. A file outside the listing that the plain test path rule keeps may still be
/// a test source, so an implementation in one leaves the question open.
pub fn implementations_of(
    types: &mut Types,
    known: &mut Implementations,
    tests: &TestSources,
    declaration: &At,
) -> Vec<At> {
    if declaration.is(k::SOURCE_FILE) || !is_bodiless(declaration) {
        return Vec::new();
    }
    let member = declaration
        .child("name")
        .and_then(|name| name.identifier())
        .unwrap_or_default();
    let Some(owner) = declaration.parent().as_ref().and_then(owner_name) else {
        return Vec::new();
    };
    let Some((symbol, name)) = resolved_symbol(types, &owner).zip(owner.identifier()) else {
        return Vec::new();
    };
    if member.is_empty() {
        return Vec::new();
    }
    let found = known.of_type(types, symbol, &name);
    let judged = found.iter().map(|(file, node)| (file, node, tests.is_test(file)));
    let sources: Vec<_> = judged.filter(|(.., is_test)| *is_test != Some(true)).collect();
    if let Some((_, unknown, _)) = sources.iter().find(|(.., is_test)| is_test.is_none()) {
        types.refuse(&format!(
            "{unknown} is outside the file listing, so whether it is a test source is unknown"
        ));
        return Vec::new();
    }
    let handles: Vec<String> = sources.into_iter().map(|(_, node, _)| node.clone()).collect();
    nodes(types, &handles)
        .iter()
        .filter_map(|implementation| member_function(types, implementation, &member))
        .collect()
}
