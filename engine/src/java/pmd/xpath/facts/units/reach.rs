//! Which unit some code runs with, and what a call may reach.
use crate::java::pmd::tree::ROOT;
use crate::java::pmd::xpath::eval::Machine;

/// Calls that run a lambda handed to them before they return, so the lambda runs when its caller does.
const RUNS_NOW: &[&str] = &[
    "forEach",
    "forEachOrdered",
    "computeIfAbsent",
    "computeIfPresent",
    "compute",
    "merge",
    "replaceAll",
    "removeIf",
    "collect",
    "sort",
    "ifPresent",
    "ifPresentOrElse",
    "orElseGet",
    "orElseThrow",
    "anyMatch",
    "allMatch",
    "noneMatch",
    "reduce",
    "max",
    "min",
];

/// Stream steps that run a lambda only once a terminal call of the same chain pulls the items through.
const RUNS_WITH_CHAIN: &[&str] = &[
    "map",
    "mapToInt",
    "mapToLong",
    "mapToObj",
    "filter",
    "flatMap",
    "peek",
    "sorted",
    "takeWhile",
    "dropWhile",
];

/// Stream steps that take no lambda and leave the items to a later step.
const PASSES_ON: &[&str] = &["distinct", "limit", "skip"];

/// The terminal stream calls that pull the items of their chain through before they return.
const TERMINALS: &[&str] = &[
    "forEach",
    "forEachOrdered",
    "collect",
    "toList",
    "toArray",
    "reduce",
    "count",
    "sum",
    "average",
    "min",
    "max",
    "anyMatch",
    "allMatch",
    "noneMatch",
    "findFirst",
    "findAny",
];

impl Machine<'_, '_> {
    /// The unit a node runs in: its nearest method, constructor, initializer or field initializer, through every lambda
    /// that a call runs before it returns. `None` inside code that runs at some other time (a lambda kept or handed
    /// elsewhere, an anonymous class) or outside any unit.
    pub fn unit_of(&self, node: u32) -> Option<u32> {
        let mut at = node;
        loop {
            let up = self.above(at)?;
            match self.name(up) {
                "MethodDeclaration" | "ConstructorDeclaration" | "Initializer" => return Some(up),
                "FieldDeclaration" => return (self.name(at) == "VariableDeclarator").then_some(up),
                "LambdaExpression" if !self.runs_now(up) => return None,
                "ClassBody" | "AnonymousClassDeclaration" | "EnumBody" | "RecordBody" => return None,
                _ => {}
            }
            at = up;
        }
    }

    /// The call a lambda or method reference is an argument of.
    fn call_given(&self, argument: u32) -> Option<u32> {
        let list = self.above(argument).filter(|list| self.name(*list) == "ArgumentList")?;
        self.above(list).filter(|call| self.name(*call) == "MethodCall")
    }

    /// Whether the call a lambda is handed to runs it before it returns, or a later call of the chain does.
    fn runs_now(&self, lambda: u32) -> bool {
        self.handed_now(lambda)
            || self.call_given(lambda).is_some_and(|call| {
                let name = self.text_of(call, "MethodName");
                name.is_some_and(|name| RUNS_WITH_CHAIN.contains(&&*name)) && self.pulled(call)
            })
    }

    /// Whether a call or method reference not placed on the object itself may still reach a method of the class whose
    /// body is given: its receiver's type is that class, or is unknown and the receiver is a name (a variable, field or
    /// type) rather than the result of another call.
    pub fn may_reach(&self, call: u32, body: u32) -> bool {
        let Some(receiver) = self.tree.nodes[call as usize].children.first().copied() else {
            return true;
        };
        if self.name(receiver) == "ArgumentList" || self.name(receiver) == "ThisExpression" {
            return true;
        }
        let owner = self.parent(body);
        let simple = if owner == ROOT {
            None
        } else {
            self.text_of(owner, "SimpleName")
        };
        match (Self::class_name(self.node_type(receiver)), simple) {
            (Some(kind), Some(simple)) => kind.rsplit(['.', '$']).next() == Some(&*simple),
            _ => matches!(
                self.name(receiver),
                "VariableAccess" | "FieldAccess" | "AmbiguousName" | "TypeExpression"
            ),
        }
    }

    /// Whether a lambda or method reference is handed straight to a call that runs it before returning.
    pub fn handed_now(&self, function: u32) -> bool {
        let call = self.call_given(function);
        call.and_then(|call| self.text_of(call, "MethodName"))
            .is_some_and(|name| RUNS_NOW.contains(&&*name))
    }

    /// Whether a stream step is the receiver, directly or through other steps, of a terminal call.
    fn pulled(&self, step: u32) -> bool {
        let mut at = step;
        while let Some(up) = self.above(at) {
            if self.name(up) != "MethodCall" || self.tree.nodes[up as usize].children.first() != Some(&at) {
                return false;
            }
            let Some(name) = self.text_of(up, "MethodName") else {
                return false;
            };
            if TERMINALS.contains(&&*name) {
                return true;
            }
            if !RUNS_WITH_CHAIN.contains(&&*name) && !PASSES_ON.contains(&&*name) {
                return false;
            }
            at = up;
        }
        false
    }

    /// Whether a call or method reference is on the object itself: no receiver, or `this`.
    pub fn is_own_call(&self, node: u32) -> bool {
        let Some(first) = self.tree.nodes[node as usize].children.first().copied() else {
            return false;
        };
        let this = self.name(first) == "ThisExpression" && self.tree.nodes[first as usize].children.is_empty();
        this || (self.name(node) == "MethodCall" && self.name(first) == "ArgumentList")
    }
}
