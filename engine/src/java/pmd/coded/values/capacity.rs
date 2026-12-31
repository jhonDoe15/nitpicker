//! String builders that are given more literal text than the capacity they start with.
use crate::java::pmd::coded::constants::{Const, const_value, written};
use crate::java::pmd::coded::ctx::{Ctx, Hit};
use crate::java::pmd::coded::flow::initializer;
use crate::java::pmd::coded::hit_with;
use crate::java::pmd::coded::message::TypePrinter;
use crate::java::pmd::coded::performance::fold::Constant;
use std::collections::BTreeMap;

const DEFAULT_CAPACITY: i64 = 16;
const UNKNOWN: i64 = -1;
const BUILDERS: &[&str] = &["java.lang.StringBuilder", "java.lang.StringBuffer"];

/// What is known of the text in a builder. `reported` is the node that gave it its capacity.
struct Buffer {
    reported: Option<u32>,
    capacity: i64,
    length: i64,
    /// The text that each branch adds, by the outermost `if` or `switch` around the branch: only one branch runs.
    branches: BTreeMap<u32, BTreeMap<u32, i64>>,
}

impl Buffer {
    fn new(reported: Option<u32>, capacity: i64, length: i64) -> Buffer {
        Buffer {
            reported,
            capacity,
            length,
            branches: BTreeMap::new(),
        }
    }

    fn overflows(&mut self) -> bool {
        let longest = |blocks: &BTreeMap<u32, i64>| blocks.values().copied().max().unwrap_or(0).max(0);
        self.length += self.branches.values().map(longest).sum::<i64>();
        self.branches.clear();
        self.capacity >= 0 && self.length > self.capacity
    }

    fn add_branch(&mut self, ctx: &Ctx, branch: u32, length: i64) {
        let outermost = |name: &str| ctx.ancestors(branch).filter(|at| ctx.is(*at, name)).last();
        let Some(choice) = outermost("IfStatement").or_else(|| outermost("SwitchStatement")) else {
            return;
        };
        *self.branches.entry(choice).or_default().entry(branch).or_default() += length;
    }

    fn append(&mut self, ctx: &Ctx, call: u32) {
        let length = appended(ctx, call);
        if let Some(choice) = ctx.enclosing(call, &["IfStatement"]) {
            let then = ctx.nth(choice, 1).filter(|then| holds(ctx, *then, call));
            if let Some(branch) = then.or_else(|| ctx.nth(choice, 2)) {
                self.add_branch(ctx, branch, length);
            }
        } else if ctx.enclosing(call, &["SwitchStatement"]).is_some() {
            if let Some(branch) = ctx.enclosing(call, &["SwitchFallthroughBranch", "SwitchArrowBranch"]) {
                self.add_branch(ctx, branch, length);
            }
        } else {
            self.length += length;
        }
    }

    fn call(&mut self, ctx: &Ctx, call: u32) {
        let first = || ctx.arguments(call).first().map_or(UNKNOWN, |size| whole(ctx, *size));
        match ctx.method_name(call).as_str() {
            "append" => self.append(ctx, call),
            "setLength" => {
                let length = first();
                if self.capacity != UNKNOWN && length > self.capacity {
                    self.capacity = length;
                    self.reported = Some(call);
                }
                self.length = length;
            }
            "ensureCapacity" => {
                let capacity = first();
                if capacity > self.capacity {
                    self.capacity = capacity;
                    self.reported = Some(call);
                }
            }
            _ => {}
        }
    }

    /// Follows an assignment to the variable. One that creates a buffer takes the place of this one, which it gives back.
    fn assign(&mut self, ctx: &Ctx, assignment: u32) -> Option<Buffer> {
        let assigned = Buffer::created(ctx, ctx.nth(assignment, 1));
        if assigned.reported.is_some() {
            return Some(std::mem::replace(self, assigned));
        }
        self.length += assigned.length;
        None
    }

    /// The buffer that an expression creates, with the calls chained to its constructor.
    fn created(ctx: &Ctx, expression: Option<u32>) -> Buffer {
        let mut buffer = Buffer::new(None, UNKNOWN, 0);
        let mut at = expression;
        while let Some(call) = at.filter(|at| ctx.is(*at, "MethodCall")) {
            buffer.call(ctx, call);
            at = ctx.nth(call, 0);
        }
        let Some(creation) = at.filter(|at| ctx.is(*at, "ConstructorCall")) else {
            return buffer;
        };
        let [argument] = ctx.arguments(creation)[..] else {
            return Buffer::new(Some(creation), DEFAULT_CAPACITY, buffer.length);
        };
        if !ctx.type_is(argument, "java.lang.String") {
            return Buffer::new(Some(creation), whole(ctx, argument), buffer.length);
        }
        match const_value(ctx, argument) {
            Ok(Some(Const::Text(text))) => {
                let length = units(&text);
                Buffer::new(Some(creation), DEFAULT_CAPACITY + length, length + buffer.length)
            }
            _ => buffer,
        }
    }
}

/// Whether a node is among the descendants of another one that PMD's rules walk.
fn holds(ctx: &Ctx, outer: u32, inner: u32) -> bool {
    let mut between = ctx.ancestors(inner).take_while(|at| *at >= outer);
    outer < inner && inner <= ctx.tree.last[outer as usize] && between.all(|at| at == outer || !ctx.boundary(at))
}

fn units(text: &str) -> i64 {
    text.encode_utf16().count() as i64
}

/// The value of a constant `int` or `char` expression.
fn whole(ctx: &Ctx, expression: u32) -> i64 {
    match const_value(ctx, expression) {
        Ok(Some(Const::Number(Constant::Int(value)))) => i64::from(value),
        Ok(Some(Const::Number(Constant::Char(value)))) => i64::from(value),
        _ => UNKNOWN,
    }
}

fn literal_length(ctx: &Ctx, literal: u32) -> i64 {
    let is_character = |parent: u32| ctx.is(parent, "CastExpression") && ctx.type_is(parent, "char");
    match ctx.name(literal) {
        "StringLiteral" => ctx.string_value(literal).map_or(0, |text| units(&text)),
        "CharLiteral" => 1,
        "NumericLiteral" if ctx.parent(literal).is_some_and(is_character) => 1,
        "NumericLiteral" => {
            let value = const_value(ctx, literal).ok().flatten();
            value.and_then(|value| written(&value)).map_or(0, |text| units(&text))
        }
        _ => 0,
    }
}

/// How much literal text the arguments of an `append` hold, those of calls inside them left out.
fn appended(ctx: &Ctx, call: u32) -> i64 {
    let arguments = ctx
        .kid(call, "ArgumentList")
        .map_or_default(|list| ctx.descendants(list));
    let own = arguments.into_iter().filter(|at| ctx.name(*at).ends_with("Literal"));
    own.filter(|literal| ctx.enclosing(*literal, &["MethodCall"]) == Some(call))
        .map(|literal| literal_length(ctx, literal))
        .sum()
}

fn report(ctx: &Ctx, variable: u32, mut buffer: Buffer) -> Option<Hit> {
    let node = buffer.reported.filter(|_| buffer.overflows())?;
    let kind = ctx.type_of(variable)?;
    let name = kind.erased().name();
    let (capacity, length) = (buffer.capacity.to_string(), buffer.length.to_string());
    Some(hit_with(node, &[TypePrinter::simple(&name), &capacity, &length]))
}

fn follow(ctx: &Ctx, variable: u32, out: &mut Vec<Hit>) {
    let mut buffer = Buffer::created(ctx, initializer(ctx, variable));
    for &usage in ctx.usages().of_variable(variable) {
        let Some(parent) = ctx.parent(usage) else { continue };
        if ctx.is(parent, "AssignmentExpression") {
            out.extend(
                buffer
                    .assign(ctx, parent)
                    .and_then(|before| report(ctx, variable, before)),
            );
            continue;
        }
        let chain = ctx.ancestors(usage).take_while(|at| ctx.is(*at, "MethodCall"));
        for call in chain {
            buffer.call(ctx, call);
        }
    }
    out.extend(report(ctx, variable, buffer));
}

pub fn insufficient_string_buffer_declaration(ctx: &Ctx, out: &mut Vec<Hit>) {
    for &variable in ctx.all("VariableId") {
        if BUILDERS.iter().any(|name| ctx.type_is(variable, name)) {
            follow(ctx, variable, out);
        }
    }
}
