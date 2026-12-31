//! What a typed rule asks the compiler, for the file being linted: the type of a node, the parts of a union,
//! a property, the owner of a declaration. Answers are kept for the run; the first error of the server ends it.
use super::offsets::Utf16;
use crate::typescript::types::ahead::Ahead;
use crate::typescript::types::direct::Answer;
use crate::typescript::types::nodes::parse_handle;
use crate::typescript::types::server::{Signature, Symbol, Type};
use crate::typescript::types::session::Session;
use crate::typescript::types::tables::{kind, type_flags};
use rustc_hash::FxHashMap;
use serde::Deserialize;
use serde_json::json;
use std::any::{Any, TypeId};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

pub struct Types {
    pub(crate) session: Session,
    program: HashSet<String>,
    file: String,
    offsets: Utf16,
    apparent: FxHashMap<u64, Option<Rc<Type>>>,
    parts: FxHashMap<u64, Rc<Vec<Type>>>,
    owners: FxHashMap<String, Option<String>>,
    /// By the question, the form of the answer and the type or symbol.
    answers: FxHashMap<(&'static str, TypeId, u64), Box<dyn Any>>,
    files: FxHashMap<String, FileKind>,
    located: FxHashMap<(u32, u32), Option<Type>>,
    ahead: Ahead,
    /// Verdicts a rule keeps for the run, by a key of its own; type ids stay valid for the whole session.
    pub kept: FxHashMap<String, bool>,
    /// The `Model.init(...)` calls of each model file by model name, so a file is walked once, not per loaded variable.
    pub(crate) sequelize_inits: FxHashMap<String, Rc<HashMap<String, u32>>>,
    /// State a rule keeps for the whole run, one value per type (see `effects::store`).
    pub(crate) stores: FxHashMap<TypeId, Box<dyn Any>>,
    /// What this session shares with the others of the call.
    pub(crate) common: super::effects::store::Common,
    /// The first question of this file the server could not answer: the file goes back to the plugin rules.
    pub refused: Option<String>,
    /// Whether no types are known: every question then has the answer "unknown", and none refuses the file.
    blind: bool,
    /// Whether a rule that asks waits for the typed pass.
    defers: bool,
    /// Whether a question about a type was asked since `forget_questions`.
    asked: bool,
}

#[derive(Deserialize, Default, Clone, Copy)]
pub struct FileKind {
    #[serde(default, rename = "isDefaultLibrary")]
    pub default_library: bool,
}

#[derive(Deserialize, Clone)]
struct IndexInfo {
    #[serde(default, rename = "isReadonly")]
    readonly: bool,
}

pub fn compiler_path(path: &str) -> String {
    let absolute =
        std::path::absolute(path).map_or_else(|_| path.to_string(), |absolute| absolute.to_string_lossy().into_owned());
    absolute.replace('\\', "/")
}

impl Types {
    pub fn open(compiler: &std::path::Path, tsconfig: &str) -> Result<Types, String> {
        Session::open(compiler, tsconfig).map(Types::on)
    }

    /// The rules' questions against a session that is open already.
    pub fn on(session: Session) -> Types {
        let program = session.files.iter().cloned().collect();
        Types {
            session,
            program,
            file: String::new(),
            offsets: Utf16::of(""),
            apparent: FxHashMap::default(),
            parts: FxHashMap::default(),
            owners: FxHashMap::default(),
            answers: FxHashMap::default(),
            files: FxHashMap::default(),
            located: FxHashMap::default(),
            ahead: Ahead::default(),
            kept: FxHashMap::default(),
            sequelize_inits: FxHashMap::default(),
            stores: FxHashMap::default(),
            common: Default::default(),
            refused: None,
            blind: false,
            defers: false,
            asked: false,
        }
    }

    /// Answers for a file outside every TypeScript project: no type of it is known.
    pub fn blind(path: &str, text: &str) -> Types {
        Types {
            file: compiler_path(path),
            offsets: Utf16::of(text),
            blind: true,
            ..Types::on(Session::absent())
        }
    }

    /// The same for the untyped pass of a run with a compiler, where a rule that asks gives no answer yet.
    pub fn deferring(path: &str, text: &str) -> Types {
        Types {
            defers: true,
            ..Types::blind(path, text)
        }
    }

    /// Whether the rule that ran since `forget_questions` is to run again where the compiler answers.
    pub fn is_deferred(&self) -> bool {
        self.defers && self.asked
    }

    /// The state of the pass, for the code that runs the rules; a rule calls `asks_types`.
    pub fn is_blind(&self) -> bool {
        self.blind
    }

    /// Whether questions have answers here. A rule that asks counts as one that needs types, so in the untyped pass
    /// it is left to the typed pass.
    pub fn asks_types(&mut self) -> bool {
        self.asked = true;
        !self.blind
    }

    pub fn forget_questions(&mut self) {
        self.asked = false;
    }

    /// The session, for the next project of a shared server.
    pub fn into_session(self) -> Session {
        self.session
    }

    /// Whether the program has this file, and if so, makes it the file that later questions are about.
    pub fn enter(&mut self, path: &str, text: &str) -> bool {
        let file = compiler_path(path);
        if !self.program.contains(&file) {
            return false;
        }
        if !self.file.is_empty() && self.file != file {
            self.session.release_tables_but_libraries(&file);
        }
        self.file = file;
        self.located.clear();
        self.ahead.restart();
        self.offsets = Utf16::of(text);
        self.refused = None;
        true
    }

    pub(crate) fn answered<T: Default>(&mut self, answer: Result<T, String>) -> T {
        answer.unwrap_or_else(|error| {
            self.asked = true;
            if crate::engine::settings::debugging("trace") {
                eprintln!("{}: {}", self.file, error.lines().next().unwrap_or_default());
            }
            self.refuse(&error);
            T::default()
        })
    }

    /// `getTypeAtLocation` of the compiler's node with this extent (byte offsets of the engine's tree).
    pub fn type_at(&mut self, start: u32, end: u32) -> Option<Type> {
        self.asked = true;
        if let Some(known) = self.located.get(&(start, end)) {
            return known.clone();
        }
        let found = self.type_of_extent(start, end);
        if self.refused.is_none() {
            self.located.insert((start, end), found.clone());
        }
        found
    }

    fn type_of_extent(&mut self, start: u32, end: u32) -> Option<Type> {
        if self.blind {
            return None;
        }
        let file = self.file.clone();
        let (start, end) = (self.offsets.at(start), self.offsets.at(end));
        let node = self.session.node(&file, None, start, end);
        let node = self.answered(node)?;
        if self.ahead.is_due() && !self.session.server.is_linked() {
            let asked = self.session.types_ahead(&file);
            self.answered(asked);
        }
        let found = self.session.type_of(&file, node);
        self.answered(found)
    }

    pub fn apparent(&mut self, kind: &Type) -> Option<Rc<Type>> {
        if let Some(known) = self.apparent.get(&kind.id) {
            return known.clone();
        }
        let found: Result<Option<Type>, String> = self.session.ask("getApparentType", json!({ "objectId": kind.id }));
        let found = self.answered(found).map(Rc::new);
        if self.refused.is_none() {
            self.apparent.insert(kind.id, found.clone());
        }
        found
    }

    /// The members of a union or an intersection, or the type itself.
    pub fn parts(&mut self, kind: &Type) -> Rc<Vec<Type>> {
        if kind.flags & type_flags::UNION_OR_INTERSECTION == 0 {
            return Rc::new(vec![kind.clone()]);
        }
        if let Some(known) = self.parts.get(&kind.id) {
            return Rc::clone(known);
        }
        let found: Result<Option<Vec<Type>>, String> =
            self.session.ask("getTypesOfType", json!({ "objectId": kind.id }));
        let found = Rc::new(self.answered(found).unwrap_or_default());
        if self.refused.is_none() {
            self.parts.insert(kind.id, Rc::clone(&found));
        }
        found
    }

    pub fn property(&mut self, kind: &Type, name: &str) -> Option<Rc<Symbol>> {
        let found = self.session.property_of(kind.id, name);
        self.answered(found)
    }

    /// A question about one type, asked once for the run.
    pub(crate) fn about<T: Answer + Default>(
        &mut self,
        method: &'static str,
        kind: u64,
        parameters: impl FnOnce() -> serde_json::Value,
    ) -> T {
        let key = (method, TypeId::of::<T>(), kind);
        if let Some(known) = self.answers.get(&key).and_then(|known| known.downcast_ref::<T>()) {
            return known.clone();
        }
        let asked = method.split(':').next().unwrap_or(method);
        let found: Result<T, String> = self.session.ask(asked, parameters());
        let found = self.answered(found);
        if self.refused.is_none() {
            self.answers.insert(key, Box::new(found.clone()));
        }
        found
    }

    pub fn non_nullable(&mut self, kind: &Type) -> Option<Type> {
        self.about("getNonNullableType", kind.id, || json!({ "objectId": kind.id }))
    }

    pub fn base_constraint(&mut self, kind: &Type) -> Option<Type> {
        self.about("getBaseConstraintOfType", kind.id, || json!({ "type": kind.id }))
    }

    /// The generic type a type reference instantiates, when the type is one.
    pub fn target(&mut self, kind: &Type) -> Option<Type> {
        kind.target?;
        self.about("getTargetOfType", kind.id, || json!({ "objectId": kind.id }))
    }

    pub fn base_types(&mut self, kind: &Type) -> Vec<Type> {
        let found: Option<Vec<Type>> = self.about("getBaseTypes", kind.id, || json!({ "type": kind.id }));
        found.unwrap_or_default()
    }

    /// Whether the type has an index signature that is not read-only.
    pub fn has_mutable_index(&mut self, kind: &Type) -> bool {
        let found: Option<Vec<IndexInfo>> = self.about("getIndexInfosOfType", kind.id, || json!({ "type": kind.id }));
        found.unwrap_or_default().iter().any(|info| !info.readonly)
    }

    pub fn has_index(&mut self, kind: &Type) -> bool {
        let found: Option<Vec<IndexInfo>> = self.about("getIndexInfosOfType", kind.id, || json!({ "type": kind.id }));
        found.is_some_and(|infos| !infos.is_empty())
    }

    /// The call signatures of the type or its construct ones.
    pub fn signatures_of(&mut self, kind: &Type, construct: bool) -> Rc<Vec<Signature>> {
        let found = self.session.signatures_of(kind, construct);
        self.answered(found)
    }

    pub fn signature_count(&mut self, kind: &Type, construct: bool) -> usize {
        self.signatures_of(kind, construct).len()
    }

    pub fn symbol(&mut self, kind: &Type) -> Option<Rc<Symbol>> {
        let found = self.session.symbol_of_type(kind);
        self.answered(found)
    }

    pub fn properties(&mut self, kind: &Type) -> Vec<Symbol> {
        let found: Option<Vec<Symbol>> = self.about("getPropertiesOfType", kind.id, || json!({ "type": kind.id }));
        found.unwrap_or_default()
    }

    /// Whether the file of a declaration is a default library file.
    pub fn file_kind(&mut self, declaration: &str) -> FileKind {
        let Some((_, _, path)) = parse_handle(declaration) else {
            return FileKind::default();
        };
        if let Some(known) = self.files.get(path) {
            return *known;
        }
        let found: Result<Option<FileKind>, String> =
            self.session.ask("getSourceFileMetadata", json!({ "file": path }));
        let found = self.answered(found).unwrap_or_default();
        if self.refused.is_none() {
            self.files.insert(path.to_string(), found);
        }
        found
    }

    /// The file questions are about, as the compiler names it.
    pub fn file(&self) -> &str {
        &self.file
    }

    /// Leaves the file to the ESLint-plugin rule when a question has no trustworthy answer.
    pub fn refuse(&mut self, reason: &str) {
        if !self.blind {
            self.refused.get_or_insert_with(|| reason.to_string());
        }
    }

    /// The compiler's name for the node of this kind and extent (byte offsets of the engine's tree).
    pub fn handle_at(&mut self, kind: Option<u32>, start: u32, end: u32) -> Option<String> {
        self.asked = true;
        if self.blind {
            return None;
        }
        let file = self.file.clone();
        let (start, end) = (self.offsets.at(start), self.offsets.at(end));
        let handle = self.session.handle(&file, kind, start, end);
        self.answered(handle)
    }

    /// The declaration of the signature `getResolvedSignature` picks for a call or `new` expression.
    pub fn resolved_declaration(&mut self, call: u32, start: u32, end: u32) -> Option<String> {
        let handle = self.handle_at(Some(call), start, end)?;
        self.resolved_declaration_of(&handle)
    }

    /// The same for a call or `new` expression of any file of the program, by its handle.
    pub fn resolved_declaration_of(&mut self, call: &str) -> Option<String> {
        self.resolved_signature(call)?.declaration
    }

    pub fn leading_parameters(&mut self, declaration: &str) -> Option<Vec<(String, String)>> {
        let (index, _, path) = parse_handle(declaration)?;
        if is_declaration_file(path) || path.contains("/node_modules/") || self.file_kind(declaration).default_library {
            return None;
        }
        let table = self.session.table(path);
        let table = self.answered(table.map(Some))?;
        if table.kind(index) == kind::JS_DOC_SIGNATURE || table.is_reparsed(index) {
            return None;
        }
        let mut names = Vec::new();
        for parameter in table.listed(index, "parameters") {
            let name = table
                .child(parameter, "name")
                .filter(|name| table.kind(*name) == kind::IDENTIFIER);
            let Some(name) = name.filter(|_| table.child(parameter, "dotDotDotToken").is_none()) else {
                break;
            };
            let text = table.text(name).unwrap_or_default();
            if text != "this" {
                let annotation = table
                    .child(parameter, "type")
                    .map_or("", |annotation| table.node_text(annotation));
                names.push((text.into_owned(), annotation.to_string()));
            }
        }
        Some(names)
    }

    /// `declaration.parent.name.text`: the name of what declares the declaration, when it has a plain one.
    pub fn owner_name(&mut self, declaration: &str) -> Option<String> {
        if let Some(known) = self.owners.get(declaration) {
            return known.clone();
        }
        let (index, _, path) = parse_handle(declaration)?;
        let table = self.session.table(path);
        let table = self.answered(table.map(Some))?;
        let found = table
            .parent(index)
            .and_then(|parent| table.child(parent, "name"))
            .and_then(|name| table.text(name).map(Cow::into_owned));
        self.owners.insert(declaration.to_string(), found.clone());
        found
    }
}

/// `isDeclarationFileName`: `.d.mts`, `.d.cts`, or a `.ts` name with `.d.` in it.
pub fn is_declaration_file(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.ends_with(".d.mts") || name.ends_with(".d.cts") || (name.ends_with(".ts") && name.contains(".d."))
}

pub fn is_string_literal(kind: &Type) -> bool {
    kind.flags & type_flags::STRING_LITERAL != 0
}
