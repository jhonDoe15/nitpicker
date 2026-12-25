use super::constants::{all_fixed, assigned};
use super::source::Source;
use crate::java::bytecode::descriptor::argument_count;
use crate::java::helpers::arguments;
use crate::java::index::query::{Answer, View};
use crate::java::index::summary::{Kind, Role, Symbol};
use crate::java::index::unused_methods::framework::{harmless_on_method, harmless_on_type};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;
use tree_sitter::Node;

const PRIVATE: u32 = 0x0002;
const STATIC: u32 = 0x0008;
const VARARGS: u32 = 0x0080;
pub struct Callers<'v, 'i> {
    pub view: &'v View<'i>,
    sources: RefCell<HashMap<String, Option<Rc<Source>>>>,
    known: RefCell<HashMap<(Symbol, usize), bool>>,
}

impl<'v, 'i> Callers<'v, 'i> {
    pub fn new(view: &'v View<'i>) -> Self {
        Callers {
            view,
            sources: RefCell::default(),
            known: RefCell::default(),
        }
    }

    pub fn source(&self, path: &str) -> Option<Rc<Source>> {
        if let Some(found) = self.sources.borrow().get(path) {
            return found.clone();
        }
        let read = Source::read(path).map(Rc::new);
        self.sources.borrow_mut().insert(path.to_string(), read.clone());
        read
    }

    pub fn symbol(&self, source: &Source, method: Node) -> Option<Symbol> {
        let names = &self.view.index.names;
        let owner = self.view.type_of(names.find(&source.owner(method))?)?;
        let (name, arity) = (source.name(method), source.parameters(method).len());
        let mut found = owner.members.iter().map(|member| member.name).filter(|member| {
            let signature = names
                .text(*member)
                .split_once('#')
                .map_or("", |(_, signature)| signature);
            signature
                .strip_prefix(name)
                .is_some_and(|desc| desc.starts_with('(') && argument_count(desc) == arity)
        });
        found.next().filter(|_| found.next().is_none())
    }

    pub fn fixed(&self, method: Symbol, at: usize) -> bool {
        if let Some(known) = self.known.borrow().get(&(method, at)) {
            return *known;
        }
        self.known.borrow_mut().insert((method, at), false);
        let fixed = self.given(method, at).unwrap_or(false);
        self.known.borrow_mut().insert((method, at), fixed);
        fixed
    }

    fn given(&self, method: Symbol, at: usize) -> Option<bool> {
        let (view, names) = (self.view, &self.view.index.names);
        let (owner, signature) = names.text(method).split_once('#')?;
        let (name, desc) = signature.split_at(signature.find('(')?);
        let arity = argument_count(desc);
        let declaring = view.type_of(names.find(owner)?)?;
        let member = declaring.members.iter().find(|member| member.name == method)?;
        let inherited = member.access & (PRIVATE | STATIC) == 0;
        if inherited && !self.family_closed(declaring.name)
            || member.access & VARARGS != 0
            || name.starts_with("set")
            || !self.closed(method)
        {
            return None;
        }
        let own = self.source(&declaring.source.as_ref()?.to_string_lossy())?;
        let written = own
            .nodes("method_declaration")
            .into_iter()
            .find(|node| self.symbol(&own, *node) == Some(method))?;
        if assigned(&own, written, (*own.parameters(written).get(at)?)?) {
            return None;
        }
        let Answer::Known(users) = view.users(method) else {
            return None;
        };
        let mut files = BTreeSet::new();
        for user in users.iter().filter(|user| user.role != Role::Test) {
            let from = names.text(user.from).split('#').next()?;
            let source = view.type_of(names.find(from)?)?.source.as_ref()?;
            if user.kind != Kind::Call || source.extension()? != "java" {
                return None;
            }
            files.insert(source.to_string_lossy().into_owned());
        }
        let calls_fixed = |path: &String| self.calls_fixed(path, (name, arity), at);
        Some(!files.is_empty() && files.iter().all(calls_fixed))
    }

    fn closed(&self, method: Symbol) -> bool {
        std::iter::once(method)
            .chain(self.view.overridden(method))
            .all(|found| self.called_by_code_only(found) == Some(true))
    }

    fn called_by_code_only(&self, method: Symbol) -> Option<bool> {
        let (view, names) = (self.view, &self.view.index.names);
        let owner = view.type_of(names.find(names.text(method).split('#').next()?)?)?;
        let member = owner.members.iter().find(|member| member.name == method)?;
        let harmless = member
            .annotations
            .iter()
            .all(|annotation| harmless_on_method(names.text(*annotation)));
        let closed = view.published(method) == Answer::Known(false) && !view.named(method);
        Some(closed && harmless && self.plain_type(owner.name))
    }

    fn plain_type(&self, name: Symbol) -> bool {
        let names = &self.view.index.names;
        let annotated = self.view.type_of(name).map(|found| &found.annotations);
        annotated.is_some_and(|all| all.iter().all(|annotation| harmless_on_type(names.text(*annotation))))
    }

    fn family_closed(&self, declaring: Symbol) -> bool {
        let Answer::Known(below) = self.view.subtypes(declaring) else {
            return false;
        };
        std::iter::once(declaring)
            .chain(below)
            .all(|name| self.plain_type(name) && !self.view.extends_outside(name))
    }

    fn calls_fixed(&self, path: &str, (name, arity): (&str, usize), at: usize) -> bool {
        let Some(source) = self.source(path) else { return false };
        let last = |node: Node| {
            source
                .identifiers(node)
                .last()
                .is_some_and(|part| source.text(*part) == name)
        };
        let referenced = source.nodes("method_reference").into_iter().any(last);
        let calls: Vec<Vec<Node>> = source
            .nodes("method_invocation")
            .into_iter()
            .filter(|call| source.name(*call) == name)
            .map(arguments)
            .filter(|arguments| arguments.len() == arity)
            .collect();
        let given = |method: Node, at: usize| {
            self.symbol(&source, method)
                .is_some_and(|method| self.fixed(method, at))
        };
        !referenced
            && !calls.is_empty()
            && calls
                .iter()
                .all(|arguments| all_fixed(self, &source, arguments[at], &given))
    }
}
