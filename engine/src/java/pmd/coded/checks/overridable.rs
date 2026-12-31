//! Calls from a constructor that reach a method a subclass can override.
use crate::java::pmd::coded::ctx::{Ctx, Hit};
use crate::java::pmd::coded::hit;
use crate::java::pmd::coded::message::{TypePrinter, receiver, shown_parameters};
use crate::java::pmd::coded::written::{Declared, class_bounds, declared_text, on_type, written_parameters};
use crate::java::types::expr::Call;
use crate::java::types::model::{Method, Type, flag};
use std::collections::HashMap;

const MESSAGE: &str = "Overridable method called during object construction: {0} ";
const MESSAGE_TRANSITIVE: &str =
    "This method may call an overridable method during object construction: {0} (call stack: [{1}])";

#[derive(Clone)]
struct Step {
    declaring: String,
    method: Method,
}

struct Walk<'c, 'm, 'a, 't> {
    ctx: &'c Ctx<'m, 'a, 't>,
    unsafe_methods: HashMap<u32, Vec<Step>>,
}

fn on_this(ctx: &Ctx, call: u32) -> bool {
    ctx.qualifier(call)
        .is_none_or(|qualifier| ctx.is(qualifier, "ThisExpression") && ctx.kids(qualifier).is_empty())
}

fn overridable(method: &Method) -> bool {
    !method.is_private && !method.is_static && method.flags & flag::FINAL == 0
}

fn calls(ctx: &Ctx, body: Option<u32>) -> Vec<u32> {
    body.map_or_default(|body| {
        ctx.descendants(body)
            .into_iter()
            .filter(|at| ctx.is(*at, "MethodCall"))
            .collect()
    })
}

fn declaration(ctx: &Ctx, step: &Step) -> Option<u32> {
    ctx.all("MethodDeclaration").iter().copied().find(|&method| {
        let owner = ctx
            .enclosing_type(method)
            .and_then(|owner| ctx.class_name(owner))
            .unwrap_or_default();
        let parameters = ctx.tree.nodes[method as usize].source.map(|source| {
            ctx.machine
                .resolver
                .parameters(source.child_by_field_name("parameters"))
                .0
        });
        owner == step.declaring
            && ctx.text(method, "Name") == step.method.name
            && parameters.as_ref() == Some(&step.method.parameters)
    })
}

impl Walk<'_, '_, '_, '_> {
    fn call_reason(&mut self, call: u32, guard: &[u32]) -> Vec<Step> {
        if !on_this(self.ctx, call) {
            return Vec::new();
        }
        let Some((Call { declaring, method, .. }, _)) = self.ctx.resolved(call) else {
            return Vec::new();
        };
        let step = Step { declaring, method };
        if overridable(&step.method) {
            return vec![step];
        }
        self.method_reason(&step, guard)
    }

    fn method_reason(&mut self, step: &Step, guard: &[u32]) -> Vec<Step> {
        if step.method.is_static {
            return Vec::new();
        }
        let Some(declaration) = declaration(self.ctx, step) else {
            return Vec::new();
        };
        if guard.contains(&declaration) {
            return Vec::new();
        }
        if let Some(known) = self.unsafe_methods.get(&declaration) {
            return known.clone();
        }
        let deeper: Vec<u32> = guard.iter().copied().chain([declaration]).collect();
        let body = self.ctx.kid(declaration, "Block");
        for call in calls(self.ctx, body)
            .into_iter()
            .filter(|call| on_this(self.ctx, *call))
        {
            let reason = self.call_reason(call, &deeper);
            if !reason.is_empty() {
                let mut stack = vec![step.clone()];
                stack.extend(reason);
                self.unsafe_methods.entry(declaration).or_insert(stack);
                return self.unsafe_methods[&declaration].clone();
            }
        }
        Vec::new()
    }
}

/// The simple names of the annotations on each formal parameter of a method declaration, which PMD prints on the
/// parameter types.
fn parameter_annotations(ctx: &Ctx, method: u32) -> Vec<Vec<String>> {
    ctx.formal_parameters(method)
        .filter(|formal| !receiver(ctx, *formal))
        .map(|formal| {
            let written = ctx.declared_type(formal);
            let qualified =
                written.is_some_and(|written| ctx.is(written, "ClassType") && ctx.kid(written, "ClassType").is_some());
            let modifiers = ctx.kid(formal, "ModifierList").filter(|_| !qualified);
            let mut annotations: Vec<u32> = modifiers.map_or_default(|modifiers| {
                ctx.kids_named(modifiers, "Annotation")
                    .filter(|annotation| on_type(ctx, *annotation))
                    .collect()
            });
            annotations.extend(
                written
                    .filter(|written| ctx.is(*written, "ClassType"))
                    .map_or_default(|written| ctx.kids_named(written, "Annotation").collect::<Vec<_>>()),
            );
            annotations
                .into_iter()
                .map(|annotation| ctx.text(annotation, "SimpleName"))
                .collect()
        })
        .collect()
}

fn overload(ctx: &Ctx, step: &Step) -> String {
    let mut printer = printer_in(ctx, &step.declaring);
    let mut out = String::new();
    printer.declared(&step.declaring, &mut out);
    out.push('.');
    let mut overload = Overload {
        ctx,
        method: &step.method,
        declared: declaration(ctx, step),
        printer,
    };
    out.push_str(&overload.type_parameters());
    out.push_str(&step.method.name);
    out.push('(');
    out.push_str(&overload.parameters());
    out.push(')');
    out
}

/// A printer that knows the type variables of a class and of the classes around it.
fn printer_in<'a>(ctx: &Ctx<'_, 'a, '_>, declaring: &str) -> TypePrinter<'a> {
    let mut printer = TypePrinter::new(ctx.machine.resolver.index, false);
    let mut chain = vec![declaring.to_string()];
    while let Some(outer) = chain.last().and_then(|inner| printer.inner(inner)) {
        chain.push(outer);
    }
    for class in chain.iter().rev() {
        let known = class_bounds(ctx, &mut printer, class);
        printer.known.extend(known);
    }
    if !printer.known.is_empty() {
        printer.bounds = Some(true);
    }
    printer.implicit = chain;
    printer
}

struct Overload<'c, 'm, 'a, 't> {
    ctx: &'c Ctx<'m, 'a, 't>,
    method: &'c Method,
    /// The declaration of the method in this file.
    declared: Option<u32>,
    printer: TypePrinter<'a>,
}

impl Overload<'_, '_, '_, '_> {
    /// The method's own type parameters, which the printer knows from here on.
    fn type_parameters(&mut self) -> String {
        let method = self.method;
        let written = self
            .declared
            .map(|declaration| written_parameters(self.ctx, declaration))
            .filter(|own| own.len() == method.type_parameters.len());
        let own: Vec<(String, Option<String>)> = written.unwrap_or_else(|| {
            let bounded = method.type_parameters.iter().zip(&method.type_bounds);
            bounded
                .map(|(name, bound)| (name.clone(), self.printer.bound(bound)))
                .collect()
        });
        let names: Vec<Type> = own.iter().map(|(name, _)| Type::Variable(name.clone())).collect();
        self.printer.known.extend(own);
        let mut out = String::new();
        let saved = self.printer.bounds.replace(true);
        self.printer.list(&names, "<", "> ", false, &mut out);
        self.printer.bounds = saved;
        out
    }

    fn parameters(&mut self) -> String {
        let method = self.method;
        let variables: Vec<String> = self.printer.known.iter().map(|(name, _)| name.clone()).collect();
        let shown =
            shown_parameters(&method.shown, &variables).filter(|shown| shown.len() == method.generic_parameters.len());
        let parameters = shown.as_deref().unwrap_or(&method.generic_parameters);
        if let Some(written) = self.written_formals(parameters.len()) {
            return written.join(", ");
        }
        let marks = self
            .declared
            .map(|declaration| parameter_annotations(self.ctx, declaration))
            .filter(|marks| marks.len() == parameters.len());
        let mut all = Vec::new();
        for (at, parameter) in parameters.iter().enumerate() {
            let own = marks.as_ref().map_or_default(|marks| marks[at].as_slice());
            let mut out: String = own.iter().map(|mark| format!("@{mark} ")).collect();
            self.printer
                .kind(parameter, method.varargs && at + 1 == parameters.len(), &mut out);
            all.push(out);
        }
        all.join(", ")
    }

    /// The formal parameters of the declaration as PMD prints their types; `None` when one of them is not known.
    fn written_formals(&mut self, count: usize) -> Option<Vec<String>> {
        let ctx = self.ctx;
        let declared = self.declared?;
        ctx.kid(declared, "FormalParameters")?;
        let formals: Vec<u32> = ctx
            .formal_parameters(declared)
            .filter(|formal| !receiver(ctx, *formal))
            .collect();
        if formals.len() != count {
            return None;
        }
        let mut written = Vec::new();
        for formal in formals {
            let declared = Declared {
                holder: formal,
                kind: ctx.declared_type(formal)?,
                variable: ctx.kid(formal, "VariableId"),
            };
            written.push(declared_text(ctx, &mut self.printer, &declared)?);
        }
        Some(written)
    }
}

fn direct(ctx: &Ctx, call: u32, stack: &[Step]) -> bool {
    let [only] = stack else { return false };
    let generic_owner = ctx.machine.resolver.index.generic(&only.declaring);
    let own_class = ctx
        .enclosing_type(call)
        .and_then(|owner| ctx.class_name(owner))
        .as_deref()
        == Some(&only.declaring);
    only.method.type_parameters.is_empty() && (!generic_owner || own_class)
}

pub fn constructor_calls_overridable_method(ctx: &Ctx, out: &mut Vec<Hit>) {
    let mut walk = Walk {
        ctx,
        unsafe_methods: HashMap::new(),
    };
    for &constructor in ctx.all("ConstructorDeclaration") {
        let Some(owner) = ctx.enclosing_type(constructor) else {
            continue;
        };
        if ctx.has_modifier(owner, "final") || ctx.annotation_present(owner, "lombok.Value") {
            continue;
        }
        for call in calls(ctx, ctx.kid(constructor, "Block")) {
            let stack = walk.call_reason(call, &[]);
            let Some(last) = stack.last() else { continue };
            let pattern = if direct(ctx, call, &stack) {
                MESSAGE
            } else {
                MESSAGE_TRANSITIVE
            };
            let shown: Vec<String> = stack.iter().map(|step| overload(ctx, step)).collect();
            out.push(Hit {
                args: vec![overload(ctx, last), shown.join(", ")],
                message: Some(pattern.to_string()),
                ..hit(call)
            });
        }
    }
}
