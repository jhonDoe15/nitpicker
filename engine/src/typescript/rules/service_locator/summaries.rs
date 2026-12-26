//! What a project function does with the token it is given: whether it, or a function it hands the token to,
//! looks the token up in a container. Each function is summarised once per run.
use super::container_apis::ContainerApi;
use super::lookup_sites::direct_lookup;
use super::registrations::Registrations;
use super::shapes::{
    FUNCTION_METHODS, Mode, body_parts, depth_first, functions_of, is_call_like, is_class, reference_name,
    reference_of, symbol_of,
};
use super::{Key, Locator, key};
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::typed::types::{Types, is_declaration_file};
use crate::typescript::types::tables::kind as k;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

pub struct Evidence {
    pub api: ContainerApi,
    pub file: String,
}

pub struct Lookup {
    pub wrapper: Option<String>,
    pub evidence: Rc<Evidence>,
}

pub struct Summaries<'t> {
    pub types: &'t mut Types,
    pub state: &'t mut Locator,
}

struct Scan {
    evidence: Option<Rc<Evidence>>,
    callees: Vec<At>,
}

fn outermost(node: &At) -> At {
    let mut current = node.clone();
    while let Some(parent) = current
        .parent()
        .filter(|parent| parent.is(k::PARENTHESIZED_EXPRESSION) || parent.is(k::NON_NULL_EXPRESSION))
    {
        current = parent;
    }
    current
}

fn parameter_declarations(function: &At) -> HashSet<Key> {
    let owners = if is_class(function) {
        function
            .listed("members")
            .into_iter()
            .filter(|member| member.is(k::CONSTRUCTOR))
            .collect()
    } else {
        vec![function.clone()]
    };
    owners
        .iter()
        .flat_map(|owner| owner.listed("parameters"))
        .map(|parameter| key(&parameter))
        .collect()
}

impl Summaries<'_> {
    fn is_in_registration(&mut self, node: &At) -> bool {
        Registrations {
            types: &mut *self.types,
            state: &mut *self.state,
        }
        .is_in_registration(node)
    }

    fn is_project_source(&mut self, path: &str) -> bool {
        !is_declaration_file(path) && !self.types.file_origin(path).external_library
    }

    /// `relativeFile`: the file below the folder of the tsconfig, or its whole path when it is elsewhere.
    fn relative_file(&self, path: &str) -> String {
        let directory = self.types.session.directory.trim_end_matches('/');
        match path.strip_prefix(directory).and_then(|rest| rest.strip_prefix('/')) {
            Some(below) if !below.starts_with("..") => below.to_string(),
            _ => path.to_string(),
        }
    }

    fn direct_evidence(&mut self, node: &At) -> Option<Rc<Evidence>> {
        let api = direct_lookup(self.types, node)?;
        if self.is_in_registration(node) {
            return None;
        }
        Some(Rc::new(Evidence {
            api,
            file: self.relative_file(&node.path),
        }))
    }

    fn resolved_callees(&mut self, node: &At) -> Vec<At> {
        let Some((target, mode)) = reference_of(node) else {
            return Vec::new();
        };
        let mut callees = functions_of(self.types, &target, mode);
        callees.retain(|function| self.is_project_source(&function.path));
        if callees.is_empty() || self.is_in_registration(node) {
            Vec::new()
        } else {
            callees
        }
    }

    fn refers_to_parameter(&mut self, node: &At, parameters: &HashSet<Key>) -> bool {
        depth_first(node)
            .iter()
            .filter(|part| part.is(k::IDENTIFIER))
            .any(|part| {
                let declaration = symbol_of(self.types, part).and_then(|symbol| symbol.value_declaration.clone());
                let declaration = declaration.and_then(|handle| At::of(self.types, &handle));
                let parameter =
                    declaration.and_then(|declaration| declaration.chain().find(|ancestor| ancestor.is(k::PARAMETER)));
                parameter.is_some_and(|parameter| parameters.contains(&key(&parameter)))
            })
    }

    fn any_refers(&mut self, nodes: &[At], parameters: &HashSet<Key>) -> bool {
        nodes.iter().any(|node| self.refers_to_parameter(node, parameters))
    }

    fn forwards_to_lookup(&mut self, node: &At, parameters: &HashSet<Key>) -> bool {
        if node.is(k::BINDING_ELEMENT) {
            return true;
        }
        let site = outermost(node);
        let Some(parent) = site.parent() else { return true };
        let holds = parent
            .child("expression")
            .is_some_and(|expression| expression.same(&site));
        match parent.kind() {
            k::CALL_EXPRESSION if holds => self.any_refers(&parent.listed("arguments"), parameters),
            k::PROPERTY_ACCESS_EXPRESSION if holds => FUNCTION_METHODS.contains(&reference_name(&parent).as_str()),
            k::ELEMENT_ACCESS_EXPRESSION if holds => parent
                .child("argumentExpression")
                .is_some_and(|argument| self.refers_to_parameter(&argument, parameters)),
            _ => true,
        }
    }

    fn forwards_to_callee(&mut self, node: &At, parameters: &HashSet<Key>) -> bool {
        let args = if is_call_like(node) {
            node.listed("arguments")
        } else {
            Vec::new()
        };
        reference_of(node).is_none_or(|(_, mode)| mode != Mode::Call) || self.any_refers(&args, parameters)
    }

    fn scan_body(&mut self, function: &At) -> Scan {
        let parameters = parameter_declarations(function);
        let mut callees = Vec::new();
        for node in body_parts(function).iter().flat_map(depth_first) {
            let evidence = self.direct_evidence(&node);
            if evidence.is_some() && self.forwards_to_lookup(&node, &parameters) {
                return Scan { evidence, callees };
            }
            let found = if evidence.is_none() {
                self.resolved_callees(&node)
            } else {
                Vec::new()
            };
            if !found.is_empty() && self.forwards_to_callee(&node, &parameters) {
                callees.extend(found);
            }
        }
        Scan {
            evidence: None,
            callees,
        }
    }

    fn summary_of(&mut self, function: &At) -> Scan {
        match self.state.summaries.get(&key(function)) {
            Some(known) => Scan {
                evidence: known.clone(),
                callees: Vec::new(),
            },
            None => self.scan_body(function),
        }
    }

    /// `searchFrom`: breadth first through the callees; the evidence with the functions on the way to it, or
    /// every function searched.
    fn search_from(&mut self, start: &At) -> (Option<Rc<Evidence>>, Vec<Key>) {
        let mut queue = vec![start.clone()];
        let mut parents: HashMap<Key, Option<Key>> = HashMap::from([(key(start), None)]);
        let mut next = 0;
        while next < queue.len() {
            let function = queue[next].clone();
            next += 1;
            let scan = self.summary_of(&function);
            if scan.evidence.is_some() {
                let path =
                    std::iter::successors(Some(key(&function)), |current| parents.get(current).cloned().flatten())
                        .collect();
                return (scan.evidence, path);
            }
            for callee in scan.callees {
                let known_clean = matches!(self.state.summaries.get(&key(&callee)), Some(None));
                if !(parents.contains_key(&key(&callee)) || known_clean) {
                    parents.insert(key(&callee), Some(key(&function)));
                    queue.push(callee);
                }
            }
        }
        (None, queue.iter().map(key).collect())
    }

    fn evidence_of(&mut self, function: &At) -> Option<Rc<Evidence>> {
        if !self.state.summaries.contains_key(&key(function)) {
            let (evidence, visited) = self.search_from(function);
            for each in visited {
                self.state.summaries.insert(each, evidence.clone());
            }
        }
        self.state.summaries.get(&key(function)).cloned().flatten()
    }

    /// `lookupAt`: the lookup this node is, directly or through a project function that looks its token up.
    pub fn lookup_at(&mut self, node: &At) -> Option<Lookup> {
        if let Some(evidence) = self.direct_evidence(node) {
            return Some(Lookup {
                wrapper: None,
                evidence,
            });
        }
        let callees = self.resolved_callees(node);
        let found: Vec<Option<Rc<Evidence>>> = callees.iter().map(|function| self.evidence_of(function)).collect();
        let evidence = found.into_iter().flatten().next()?;
        let (target, _) = reference_of(node)?;
        Some(Lookup {
            wrapper: Some(reference_name(&target)),
            evidence,
        })
    }
}
