//! `collectRefsInType` of `typescript/visitors/walk.ts`: the local names an export's type or signature refers to
//! (`referencedIn`), and the local calls it makes, which `walkAST` follows into their declarations until none are left.
use super::collect::DeclKind;
use oxc_ast::ast::{
    Argument, ArrowFunctionExpression, BlockStatement, CallExpression, Class, Expression, Function, FunctionBody,
    ObjectPropertyKind, Program, PropertyKey, TSAsExpression, TSSatisfiesExpression, TSTypeAssertion, TSTypeName,
    TSTypeQuery, TSTypeQueryExprName, TSTypeReference, VariableDeclarator,
};
use oxc_ast_visit::{Visit, walk};
use oxc_syntax::scope::ScopeFlags;
use std::collections::{BTreeSet, HashMap, HashSet};

pub(super) type RefsIn = HashMap<String, BTreeSet<String>>;

/// knip's `pendingCallRefs` and `pendingMemberCallRefs`; `seen` indexes the set of the `collectRefsInType` call that
/// queued it.
pub(super) enum Pending {
    Call {
        name: String,
        export: String,
        seen: usize,
    },
    Member {
        object: String,
        property: String,
        export: String,
        seen: usize,
    },
}

/// One run of `_collectRefsInType` over a node, for the export `export`.
pub(super) struct RefCollector<'r> {
    export: String,
    signature_only: bool,
    seen: usize,
    in_body: bool,
    refs: &'r mut RefsIn,
    pending: &'r mut Vec<Pending>,
}

impl<'r> RefCollector<'r> {
    pub(super) fn new(
        export: &str,
        signature_only: bool,
        seen: usize,
        refs: &'r mut RefsIn,
        pending: &'r mut Vec<Pending>,
    ) -> Self {
        RefCollector {
            export: export.to_string(),
            signature_only,
            seen,
            in_body: false,
            refs,
            pending,
        }
    }

    fn add(&mut self, name: &str) {
        self.refs
            .entry(name.to_string())
            .or_default()
            .insert(self.export.clone());
    }

    fn call(&mut self, name: &str) {
        let (name, export, seen) = (name.to_string(), self.export.clone(), self.seen);
        self.pending.push(Pending::Call { name, export, seen });
    }

    /// A `FunctionBody` or `BlockStatement`: not read for a signature, and what is under it is in a body.
    fn body(&mut self, run: impl FnOnce(&mut Self)) {
        if self.signature_only {
            return;
        }
        let outer = self.in_body;
        self.in_body = true;
        run(self);
        self.in_body = outer;
    }
}

impl<'a> Visit<'a> for RefCollector<'_> {
    fn visit_ts_type_query(&mut self, it: &TSTypeQuery<'a>) {
        if let TSTypeQueryExprName::IdentifierReference(name) = &it.expr_name {
            self.add(name.name.as_str());
        }
    }

    fn visit_ts_type_reference(&mut self, it: &TSTypeReference<'a>) {
        if let TSTypeName::IdentifierReference(name) = &it.type_name {
            self.add(name.name.as_str());
        }
        walk::walk_ts_type_reference(self, it);
    }

    fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
        match &it.callee {
            Expression::Identifier(callee) => self.call(callee.name.as_str()),
            Expression::StaticMemberExpression(member) => {
                if let Expression::Identifier(object) = &member.object {
                    let (object, property) = (object.name.to_string(), member.property.name.to_string());
                    let (export, seen) = (self.export.clone(), self.seen);
                    self.pending.push(Pending::Member {
                        object,
                        property,
                        export,
                        seen,
                    });
                }
            }
            _ => {}
        }
        if !self.in_body {
            for argument in &it.arguments {
                if let Argument::Identifier(name) = argument {
                    self.call(name.name.as_str());
                }
            }
        }
        walk::walk_call_expression(self, it);
    }

    fn visit_function_body(&mut self, it: &FunctionBody<'a>) {
        self.body(|collector| walk::walk_function_body(collector, it));
    }

    fn visit_block_statement(&mut self, it: &BlockStatement<'a>) {
        self.body(|collector| walk::walk_block_statement(collector, it));
    }

    /// In knip's tree the body of `() => value` is the expression itself, not a `FunctionBody`.
    fn visit_arrow_function_expression(&mut self, it: &ArrowFunctionExpression<'a>) {
        let Some(expression) = it.get_expression() else {
            return walk::walk_arrow_function_expression(self, it);
        };
        if let Some(parameters) = &it.type_parameters {
            self.visit_ts_type_parameter_declaration(parameters);
        }
        self.visit_formal_parameters(&it.params);
        if let Some(annotation) = &it.return_type {
            self.visit_ts_type_annotation(annotation);
        }
        self.visit_expression(expression);
    }

    fn visit_ts_as_expression(&mut self, it: &TSAsExpression<'a>) {
        if self.in_body {
            return self.visit_expression(&it.expression);
        }
        walk::walk_ts_as_expression(self, it);
    }

    fn visit_ts_satisfies_expression(&mut self, it: &TSSatisfiesExpression<'a>) {
        if self.in_body {
            return self.visit_expression(&it.expression);
        }
        walk::walk_ts_satisfies_expression(self, it);
    }

    fn visit_ts_type_assertion(&mut self, it: &TSTypeAssertion<'a>) {
        if self.in_body {
            return self.visit_expression(&it.expression);
        }
        walk::walk_ts_type_assertion(self, it);
    }

    fn visit_variable_declarator(&mut self, it: &VariableDeclarator<'a>) {
        if !self.in_body {
            return walk::walk_variable_declarator(self, it);
        }
        if let Some(init) = &it.init {
            self.visit_expression(init);
        }
    }
}

/// A declaration a pending call leads to, found again by its span.
struct Job {
    kind: DeclKind,
    start: u32,
    end: u32,
    export: String,
    seen: usize,
    member: Option<(String, String)>,
}

/// The declarations of one round of pending calls, read with `collectRefsInType(decl, export, true, seen)`.
#[derive(Default)]
pub(super) struct Finder {
    jobs: Vec<Job>,
}

impl Finder {
    pub(super) fn add(
        &mut self,
        kind: DeclKind,
        start: u32,
        end: u32,
        export: String,
        seen: usize,
        member: Option<(String, String)>,
    ) {
        self.jobs.push(Job {
            kind,
            start,
            end,
            export,
            seen,
            member,
        });
    }

    pub(super) fn run(
        self,
        program: &Program,
        refs: &mut RefsIn,
        pending: &mut Vec<Pending>,
        seen: &mut [HashSet<String>],
    ) {
        let mut matcher = Matcher {
            jobs: self.jobs,
            refs,
            pending,
            seen,
        };
        matcher.visit_program(program);
    }
}

struct Matcher<'r> {
    jobs: Vec<Job>,
    refs: &'r mut RefsIn,
    pending: &'r mut Vec<Pending>,
    seen: &'r mut [HashSet<String>],
}

impl Matcher<'_> {
    fn matching(&self, kind: DeclKind, start: u32, end: u32) -> Vec<usize> {
        let found = self.jobs.iter().enumerate().filter(|(_, job)| job.kind == kind);
        found
            .filter(|(_, job)| job.start == start && job.end == end)
            .map(|(index, _)| index)
            .collect()
    }

    fn collector(&mut self, index: usize) -> RefCollector<'_> {
        let job = &self.jobs[index];
        RefCollector::new(&job.export, true, job.seen, self.refs, self.pending)
    }

    /// The method `property` of the object a declarator starts with, as `walkAST` finds it for `object.property()`.
    fn member(&mut self, index: usize, declarator: &VariableDeclarator) {
        let Some((object, property)) = self.jobs[index].member.clone() else {
            return;
        };
        let Some(Expression::ObjectExpression(init)) = &declarator.init else {
            return;
        };
        let value = init.properties.iter().find_map(|item| match item {
            ObjectPropertyKind::ObjectProperty(it) => match &it.key {
                PropertyKey::StaticIdentifier(key) if key.name == property.as_str() => Some(&it.value),
                _ => None,
            },
            ObjectPropertyKind::SpreadProperty(_) => None,
        });
        let seen = self.jobs[index].seen;
        match value {
            Some(Expression::ArrowFunctionExpression(arrow)) => {
                self.seen[seen].insert(format!("{object}.{property}"));
                self.collector(index).visit_arrow_function_expression(arrow);
            }
            Some(Expression::FunctionExpression(function)) => {
                self.seen[seen].insert(format!("{object}.{property}"));
                self.collector(index).visit_function(function, ScopeFlags::Function);
            }
            _ => {}
        }
    }
}

impl<'a> Visit<'a> for Matcher<'_> {
    fn visit_function(&mut self, it: &Function<'a>, flags: ScopeFlags) {
        for index in self.matching(DeclKind::Function, it.span.start, it.span.end) {
            self.collector(index).visit_function(it, flags);
        }
        walk::walk_function(self, it, flags);
    }

    fn visit_class(&mut self, it: &Class<'a>) {
        for index in self.matching(DeclKind::Class, it.span.start, it.span.end) {
            self.collector(index).visit_class(it);
        }
        walk::walk_class(self, it);
    }

    fn visit_variable_declarator(&mut self, it: &VariableDeclarator<'a>) {
        for index in self.matching(DeclKind::Variable, it.span.start, it.span.end) {
            match self.jobs[index].member {
                Some(_) => self.member(index, it),
                None => self.collector(index).visit_variable_declarator(it),
            }
        }
        walk::walk_variable_declarator(self, it);
    }
}
