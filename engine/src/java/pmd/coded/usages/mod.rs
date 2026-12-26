//! Which declaration each variable name of a file stands for, as PMD's usage resolution finds it: every
//! `VariableAccess` and `FieldAccess` tied to the `VariableId` of this file it reads or writes.
mod fields;
mod patterns;
mod reach;
mod statements;

use super::ctx::Ctx;
use std::collections::{HashMap, HashSet};

/// Nodes a search for the `break`s of a loop does not enter, as PMD's find boundaries.
const BOUNDARIES: &[&str] = &[
    "ClassDeclaration",
    "EnumDeclaration",
    "RecordDeclaration",
    "AnnotationTypeDeclaration",
    "AnonymousClassDeclaration",
    "LambdaExpression",
    "LocalClassStatement",
];

/// Nodes that open a scope for all their children.
const SCOPES: &[&str] = &[
    "MethodDeclaration",
    "ConstructorDeclaration",
    "LambdaExpression",
    "CatchClause",
    "CompactConstructorDeclaration",
    "Initializer",
];

#[derive(Default)]
pub struct Usages {
    of: HashMap<u32, Vec<u32>>,
    declared: HashMap<u32, u32>,
    lost: HashSet<u32>,
}

impl Usages {
    pub fn of(ctx: &Ctx) -> Usages {
        let mut walk = Walk {
            ctx,
            names: Vec::new(),
            fields: Vec::new(),
            types: HashMap::new(),
            found: Usages::default(),
            again: None,
        };
        walk.types = walk.types_in_file();
        for root in 0..ctx.tree.nodes.len() as u32 {
            if ctx.parent(root).is_none() {
                walk.node(root);
            }
        }
        walk.qualified();
        walk.found.of.values_mut().for_each(|accesses| accesses.sort_unstable());
        walk.found
    }

    /// The accesses of a variable in its file, in document order.
    pub fn of_variable(&self, variable: u32) -> &[u32] {
        self.of.get(&variable).map_or_default(Vec::as_slice)
    }

    /// The `VariableId` an access stands for, when it is declared in this file.
    pub fn declaration(&self, access: u32) -> Option<u32> {
        self.declared.get(&access).copied()
    }

    /// Whether a `FieldAccess` reads through a receiver PMD gives no type, so that it names no field at all.
    pub fn untyped_receiver(&self, access: u32) -> bool {
        self.lost.contains(&access)
    }
}

struct Walk<'c, 'm, 'a, 't> {
    ctx: &'c Ctx<'m, 'a, 't>,
    names: Vec<(String, u32)>,
    fields: Vec<Vec<(String, u32)>>,
    types: HashMap<String, Vec<(String, u32)>>,
    found: Usages,
    again: Option<u32>,
}

impl Walk<'_, '_, '_, '_> {
    fn declare(&mut self, variable: u32) {
        let name = self.ctx.text(variable, "Name");
        self.names.push((name, variable));
    }

    fn bind(&mut self, access: u32, variable: u32) {
        if let Some(earlier) = self.found.declared.insert(access, variable) {
            self.found
                .of
                .entry(earlier)
                .or_default()
                .retain(|known| *known != access);
        }
        self.found.of.entry(variable).or_default().push(access);
    }

    fn scoped(&mut self, run: impl FnOnce(&mut Self)) {
        let mark = self.names.len();
        run(self);
        self.names.truncate(mark);
    }

    fn kids_of(&mut self, id: u32) {
        for kid in self.ctx.kids(id).to_vec() {
            self.node(kid);
        }
    }

    /// PMD's `SymbolTableResolver` visitor for every node that is not taken as a statement of a block.
    fn node(&mut self, id: u32) {
        let ctx = self.ctx;
        let kids = ctx.kids(id);
        match ctx.name(id) {
            "ClassBody" | "EnumBody" | "RecordBody" | "AnnotationTypeBody" => {
                let fields = self.type_fields(id);
                self.fields.push(fields.clone());
                self.scoped(|walk| {
                    walk.names.extend(fields);
                    walk.kids_of(id);
                });
                self.fields.pop();
            }
            name if SCOPES.contains(&name) => self.scoped(|walk| walk.kids_of(id)),
            "Block" => self.scoped(|walk| walk.block_like(kids)),
            "SwitchStatement" | "SwitchExpression" => self.switch(id),
            "ForeachStatement" => self.scoped(|walk| walk.foreach(kids)),
            "TryStatement" => self.try_statement(id),
            "InfixExpression" => self.infix(id),
            "ConditionalExpression" => self.conditional(kids),
            "AnonymousClassDeclaration" if self.again.is_some() => {}
            "VariableId" | "VariableAccess" | "FieldAccess" => {
                self.name(id);
                self.kids_of(id);
            }
            _ => self.kids_of(id),
        }
    }

    fn foreach(&mut self, kids: &[u32]) {
        let ctx = self.ctx;
        if let Some(iterable) = kids.get(1) {
            self.node(*iterable);
        }
        let declarator = kids
            .first()
            .and_then(|declaration| ctx.kid(*declaration, "VariableDeclarator"));
        if let Some(variable) = declarator.and_then(|declarator| ctx.kid(declarator, "VariableId")) {
            self.declare(variable);
        }
        kids.iter().skip(2).for_each(|body| self.node(*body));
    }

    /// The resources are in scope in the block, not in the `catch` and `finally` clauses.
    fn try_statement(&mut self, id: u32) {
        let ctx = self.ctx;
        self.scoped(|walk| {
            for resource in ctx.kid(id, "ResourceList").map_or_default(|list| ctx.kids(list)) {
                match ctx.nth(*resource, 0) {
                    Some(declaration) if ctx.is(declaration, "LocalVariableDeclaration") => {
                        walk.declaration_statement(declaration);
                    }
                    Some(concise) => walk.node(concise),
                    None => {}
                }
            }
            if let Some(body) = ctx.kid(id, "Block") {
                walk.node(body);
            }
        });
        for kid in ctx.kids(id) {
            if !matches!(ctx.name(*kid), "ResourceList" | "Block") {
                self.node(*kid);
            }
        }
    }

    /// The right side of `&&` and `||` sees the pattern variables of the left one.
    fn infix(&mut self, id: u32) {
        let ctx = self.ctx;
        let Some((left, right)) = ctx.kids(id).split_first() else {
            return;
        };
        self.node(*left);
        let bindings = self.binders(*left);
        let bound = match ctx.text(id, "Operator").as_str() {
            "&&" => bindings.when_true,
            "||" => bindings.when_false,
            _ => Vec::new(),
        };
        self.scoped(|walk| {
            walk.declare_all(&bound);
            for right in right {
                walk.node(*right);
            }
        });
    }

    fn conditional(&mut self, kids: &[u32]) {
        let Some((condition, branches)) = kids.split_first() else {
            return;
        };
        self.node(*condition);
        let bindings = self.binders(*condition);
        for (branch, bound) in branches.iter().zip([bindings.when_true, bindings.when_false]) {
            self.scoped(|walk| {
                walk.declare_all(&bound);
                walk.node(*branch);
            });
        }
    }

    /// Declares a parameter, or ties an access to the variable it stands for.
    fn name(&mut self, id: u32) {
        let ctx = self.ctx;
        match ctx.name(id) {
            "VariableId" => {
                let parent = ctx.parent(id).map(|parent| ctx.name(parent));
                if matches!(parent, Some("FormalParameter" | "LambdaParameter" | "CatchParameter")) {
                    self.declare(id);
                }
            }
            "FieldAccess" => self.field_of_this(id),
            _ if self.again.is_some_and(|declaration| !self.restamped(id, declaration)) => {}
            _ => {
                let name = ctx.text(id, "Name");
                let declared = self.names.iter().rev().find(|(known, _)| *known == name);
                let declared = declared.map(|(_, at)| *at);
                let variable = match self.inherited(id, declared, &name) {
                    Some(inherited) => inherited,
                    None => declared.or_else(|| self.imported(&name)),
                };
                if let Some(variable) = variable {
                    self.bind(id, variable);
                }
            }
        }
    }

    fn field_of_this(&mut self, access: u32) {
        let ctx = self.ctx;
        let is_on_this = ctx
            .nth(access, 0)
            .is_some_and(|first| ctx.is(first, "ThisExpression") && ctx.kids(first).is_empty());
        if !is_on_this {
            return;
        }
        let name = ctx.text(access, "Name");
        let own = self.fields.last();
        let field = own.and_then(|fields| fields.iter().find(|(known, _)| *known == name));
        if let Some(&(_, variable)) = field {
            self.bind(access, variable);
        }
    }
}
