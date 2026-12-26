//! The scopes of statements with conditions, and of switches.
use super::Walk;
use super::patterns::Bindings;
use super::reach::{break_target, can_complete_normally, is_break_target};

impl Walk<'_, '_, '_, '_> {
    /// PMD's `StatementVisitor`: visits a statement and returns the pattern variables it introduces after itself.
    /// Statements reached otherwise (the body of a `for (x : xs)` or of a `do`) skip these rules, as in PMD.
    pub fn statement(&mut self, statement: u32) -> Vec<u32> {
        let ctx = self.ctx;
        match ctx.name(statement) {
            "LabeledStatement" => ctx.nth(statement, 0).map_or_default(|inner| self.statement(inner)),
            "IfStatement" => self.if_statement(statement),
            "WhileStatement" => {
                let bindings = self.condition(ctx.nth(statement, 0));
                self.branch(ctx.nth(statement, 1), &bindings.when_true);
                self.after_loop(statement, bindings)
            }
            "ForStatement" => {
                let mut bindings = Bindings::default();
                self.scoped(|walk| bindings = walk.for_statement(statement));
                self.after_loop(statement, bindings)
            }
            _ => {
                self.node(statement);
                Vec::new()
            }
        }
    }

    /// The statements of a block, a switch group or a resource list: each declaration and each statement's
    /// introduced pattern variables are in scope for the statements after it. The caller ends the scope.
    pub fn block_like(&mut self, statements: &[u32]) {
        for &statement in statements {
            if self.ctx.is(statement, "LocalVariableDeclaration") {
                self.declaration_statement(statement);
            } else {
                let introduced = self.statement(statement);
                self.declare_all(&introduced);
            }
        }
    }

    /// A declaration among the statements of a block: PMD declares its variables one by one with their initializers,
    /// then visits the declaration once more as a statement, with all its variables in scope. That second visit
    /// gives a new scope only to the parts that open one (lambdas, switch expressions, the branches that pattern
    /// variables reach), so only names there may name a later variable of the same declaration.
    pub fn declaration_statement(&mut self, declaration: u32) {
        self.local_variables(declaration);
        if self.again.is_none() && self.ctx.below(declaration).any(|at| self.opens_scope(at)) {
            self.again = Some(declaration);
            self.kids_of(declaration);
            self.again = None;
        }
    }

    fn condition(&mut self, condition: Option<u32>) -> Bindings {
        let bindings = condition.map_or_default(|condition| self.binders(condition));
        if let Some(condition) = condition {
            self.node(condition);
        }
        bindings
    }

    /// Visits a statement that sees some pattern variables.
    fn branch(&mut self, branch: Option<u32>, bound: &[u32]) {
        if let Some(branch) = branch {
            self.scoped(|walk| {
                walk.declare_all(bound);
                walk.statement(branch);
            });
        }
    }

    fn if_statement(&mut self, statement: u32) -> Vec<u32> {
        let ctx = self.ctx;
        let (then, otherwise) = (ctx.nth(statement, 1), ctx.nth(statement, 2));
        let bindings = self.condition(ctx.nth(statement, 0));
        self.branch(then, &bindings.when_true);
        self.branch(otherwise, &bindings.when_false);
        if bindings.is_empty() {
            return Vec::new();
        }
        let completes = |branch: Option<u32>| branch.is_none_or(|branch| can_complete_normally(ctx, branch));
        match (completes(then), completes(otherwise)) {
            (true, false) => bindings.when_true,
            (false, true) => bindings.when_false,
            _ => Vec::new(),
        }
    }

    /// A loop introduces what its condition binds when false, unless a `break` can leave it.
    fn after_loop(&self, statement: u32, condition: Bindings) -> Vec<u32> {
        if !condition.when_false.is_empty() && self.no_break_out(statement) {
            condition.when_false
        } else {
            Vec::new()
        }
    }

    fn for_statement(&mut self, statement: u32) -> Bindings {
        let ctx = self.ctx;
        let mut bindings = Bindings::default();
        let Some((body, header)) = ctx.kids(statement).split_last() else {
            return bindings;
        };
        for &kid in header {
            match ctx.name(kid) {
                "ForInit" => match ctx.nth(kid, 0) {
                    Some(init) if ctx.is(init, "LocalVariableDeclaration") => self.local_variables(init),
                    _ => self.node(kid),
                },
                "ForUpdate" => self.node(kid),
                _ => {
                    bindings = self.condition(Some(kid));
                    self.declare_all(&bindings.when_true);
                }
            }
        }
        self.statement(*body);
        bindings
    }

    /// The constant a bare case label names in a switch on an enum: `Some` of its declaration when this file declares
    /// it, `Some(None)` for a constant of an enum from elsewhere, `None` when the name is no constant of the type.
    fn constant(&self, enum_type: &str, name: &str) -> Option<Option<u32>> {
        let ctx = self.ctx;
        let own = self
            .types
            .get(enum_type)
            .and_then(|fields| fields.iter().find(|(known, _)| known == name))
            .map(|(_, at)| *at);
        if let Some(variable) = own.filter(|variable| {
            ctx.parent(*variable)
                .is_some_and(|parent| ctx.is(parent, "EnumConstant"))
        }) {
            return Some(Some(variable));
        }
        let index = &ctx.machine.resolver.index;
        let (_, field) = index.field(enum_type, name)?;
        (field.flags & crate::java::types::model::flag::ENUM != 0).then_some(None)
    }

    /// Whether no `break` in a loop's body leaves the loop or a statement around it.
    fn no_break_out(&self, ring: u32) -> bool {
        let ctx = self.ctx;
        let Some(body) = ctx.kids(ring).last().copied() else {
            return true;
        };
        let containing: Vec<u32> = std::iter::once(ring)
            .chain(ctx.ancestors(ring))
            .filter(|at| is_break_target(ctx, *at))
            .collect();
        !ctx.below(body).filter(|at| ctx.is(*at, "BreakStatement")).any(|found| {
            let crossing = ctx
                .ancestors(found)
                .take_while(|at| *at != body)
                .any(|at| super::BOUNDARIES.contains(&ctx.name(at)));
            !crossing && break_target(ctx, found).is_some_and(|target| containing.contains(&target))
        })
    }

    /// PMD's switch scoping: a branch sees the pattern variables of its own label after the label; in a switch with
    /// `:` groups, the locals and pattern variables of earlier groups stay in scope for the later ones. A bare name
    /// in a label of a switch on an enum of this file names that enum's constant.
    pub fn switch(&mut self, switch: u32) {
        let ctx = self.ctx;
        let Some((tested, branches)) = ctx.kids(switch).split_first() else {
            return;
        };
        self.node(*tested);
        let tested = ctx.type_of(*tested).map(|kind| kind.erased().name());
        self.scoped(|walk| {
            for &branch in branches {
                walk.switch_branch(branch, tested.as_deref());
            }
        });
    }

    fn switch_branch(&mut self, branch: u32, tested: Option<&str>) {
        let ctx = self.ctx;
        let Some((&label, rest)) = ctx.kids(branch).split_first() else {
            return;
        };
        let bound: Vec<u32> = ctx
            .kids(label)
            .iter()
            .flat_map(|kid| self.pattern(*kid).when_true)
            .collect();
        for &kid in ctx.kids(label) {
            match tested
                .filter(|_| ctx.is(kid, "VariableAccess"))
                .and_then(|enum_type| self.constant(enum_type, &ctx.text(kid, "Name")))
            {
                Some(constant) => constant.into_iter().for_each(|variable| self.bind(kid, variable)),
                None => self.node(kid),
            }
        }
        if ctx.is(branch, "SwitchArrowBranch") {
            self.scoped(|walk| {
                walk.declare_all(&bound);
                for kid in rest {
                    walk.node(*kid);
                }
            });
        } else {
            self.declare_all(&bound);
            self.block_like(rest);
        }
    }

    /// Each variable of a declaration is in scope in its own initializer and those after it.
    pub fn local_variables(&mut self, declaration: u32) {
        let ctx = self.ctx;
        for kid in ctx.kids(declaration).to_vec() {
            if ctx.is(kid, "VariableDeclarator") {
                ctx.kid(kid, "VariableId")
                    .into_iter()
                    .for_each(|variable| self.declare(variable));
            }
            self.kids_of(kid);
        }
    }
}
