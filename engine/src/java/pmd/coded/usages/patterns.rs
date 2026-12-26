//! The scoping PMD's `SymbolTableResolver` gives statements: locals of a block from their declaration on, pattern
//! variables by the "introduced when true / when false" rules of JLS 6.3.1.
use super::Walk;

#[derive(Default)]
pub struct Bindings {
    pub when_true: Vec<u32>,
    pub when_false: Vec<u32>,
}

impl Bindings {
    fn negated(self) -> Bindings {
        Bindings {
            when_true: self.when_false,
            when_false: self.when_true,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.when_true.is_empty() && self.when_false.is_empty()
    }
}

impl Walk<'_, '_, '_, '_> {
    /// PMD's `bindersOfExpr`: the pattern variables an expression introduces when it is true and when it is false.
    pub fn binders(&self, expression: u32) -> Bindings {
        let ctx = self.ctx;
        let operand = |at: usize| ctx.nth(expression, at).map_or_default(|kid| self.binders(kid));
        match ctx.name(expression) {
            "UnaryExpression" if ctx.text(expression, "Operator") == "!" => operand(0).negated(),
            "InfixExpression" => match ctx.text(expression, "Operator").as_str() {
                "instanceof" => ctx
                    .nth(expression, 1)
                    .filter(|right| ctx.is(*right, "PatternExpression"))
                    .map_or_default(|right| self.binders(right)),
                "&&" => Bindings {
                    when_true: [operand(0).when_true, operand(1).when_true].concat(),
                    when_false: Vec::new(),
                },
                "||" => Bindings {
                    when_true: Vec::new(),
                    when_false: [operand(0).when_false, operand(1).when_false].concat(),
                },
                _ => Bindings::default(),
            },
            "PatternExpression" => ctx.nth(expression, 0).map_or_default(|pattern| self.pattern(pattern)),
            _ => Bindings::default(),
        }
    }

    pub fn pattern(&self, pattern: u32) -> Bindings {
        let ctx = self.ctx;
        match ctx.name(pattern) {
            "TypePattern" => Bindings {
                when_true: ctx
                    .kid(pattern, "VariableId")
                    .filter(|variable| ctx.text(*variable, "Name") != "_")
                    .into_iter()
                    .collect(),
                when_false: Vec::new(),
            },
            "RecordPattern" => Bindings {
                when_true: ctx.kid(pattern, "PatternList").map_or_default(|list| {
                    ctx.kids(list)
                        .iter()
                        .flat_map(|kid| self.pattern(*kid).when_true)
                        .collect()
                }),
                when_false: Vec::new(),
            },
            _ => Bindings::default(),
        }
    }

    pub fn declare_all(&mut self, variables: &[u32]) {
        for variable in variables {
            self.declare(*variable);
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

    fn opens_scope(&self, at: u32) -> bool {
        let ctx = self.ctx;
        if matches!(ctx.name(at), "LambdaExpression" | "SwitchExpression") {
            return true;
        }
        let Some(parent) = ctx.parent(at) else { return false };
        let place = ctx.kids(parent).iter().position(|kid| *kid == at).unwrap_or(0);
        let first = ctx.nth(parent, 0);
        match ctx.name(parent) {
            "InfixExpression" if place == 1 => {
                let left = first.map_or_default(|left| self.binders(left));
                match ctx.text(parent, "Operator").as_str() {
                    "&&" => !left.when_true.is_empty(),
                    "||" => !left.when_false.is_empty(),
                    _ => false,
                }
            }
            "ConditionalExpression" if place > 0 => first.is_some_and(|condition| self.may_bind(condition)),
            _ => false,
        }
    }

    /// Whether an access gets the scope of the second visit of its declaration (see `declaration_statement`).
    pub fn restamped(&self, access: u32, declaration: u32) -> bool {
        std::iter::once(access)
            .chain(self.ctx.ancestors(access))
            .take_while(|at| *at != declaration)
            .any(|at| self.opens_scope(at))
    }

    /// PMD's test of a condition's bindings against its shared empty set: `&&` and `||` always count, the rest only
    /// when they bind a pattern variable.
    fn may_bind(&self, expression: u32) -> bool {
        let ctx = self.ctx;
        match ctx.name(expression) {
            "UnaryExpression" if ctx.text(expression, "Operator") == "!" => {
                ctx.nth(expression, 0).is_some_and(|inner| self.may_bind(inner))
            }
            "InfixExpression" if matches!(ctx.text(expression, "Operator").as_str(), "&&" | "||") => true,
            _ => !self.binders(expression).is_empty(),
        }
    }
}
