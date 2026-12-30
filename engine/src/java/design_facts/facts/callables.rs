//! The `callables` of the facts.
use crate::java::design_facts::ast::{Id, Kind, text};
use crate::java::design_facts::model::MethodRef;
use crate::java::design_facts::resolve::{Ctx, Project};
use crate::java::design_facts::scan::{Body, CallFact, Use, scan};
use serde_json::{Map, Value, json};

fn set(map: &mut Map<String, Value>, key: &str, value: Value) {
    map.insert(key.to_string(), value);
}

fn mark(map: &mut Map<String, Value>, key: &str, on: bool) {
    if on {
        set(map, key, json!(true));
    }
}

impl Project<'_> {
    pub(crate) fn callable(&self, reference: MethodRef) -> Value {
        let method = self.method(reference);
        let owner = &self.types[reference.owner];
        let mut ctx = Ctx::new(self, reference.owner, &method.type_vars);
        ctx.method = Some(reference);
        let mut body = Body::default();
        let mut params = Vec::new();
        for (index, param) in method.params.iter().enumerate() {
            let ty = self.ty_of(param.ty, &ctx);
            ctx.declare_parameter(&param.name, ty.clone(), index);
            let mut entry = Map::new();
            set(&mut entry, "name", json!(param.name));
            if let Some(rendered) = ty.render(&self.types) {
                set(&mut entry, "type", json!(rendered));
            }
            mark(&mut entry, "variadic", param.varargs);
            params.push(Value::Object(entry));
            if ty.project().is_some_and(|ty| self.types[ty].is_asked()) {
                body.uses.insert(
                    index,
                    Use {
                        opaque: method.body(&self.ast).is_none(),
                        ..Use::default()
                    },
                );
            }
        }
        if let (Some(tree), Some(block)) = (method.tree, method.body(&self.ast)) {
            scan(self, &mut body, &mut ctx, tree, block);
        }
        let mut map = Map::new();
        set(&mut map, "id", json!(method.id));
        set(&mut map, "file", json!(self.units[owner.unit].file));
        set(
            &mut map,
            "name",
            json!(if method.is_constructor() {
                &owner.simple
            } else {
                &method.name
            }),
        );
        set(&mut map, "line", json!(method.line));
        let kind = if method.is_constructor() {
            "constructor"
        } else if method.accessor_field.is_some() {
            "accessor"
        } else {
            "method"
        };
        set(&mut map, "kind", json!(kind));
        set(&mut map, "owner", json!(owner.id));
        set(&mut map, "exported", json!(self.exported(reference)));
        mark(&mut map, "packaged", self.packaged(reference));
        mark(&mut map, "entry", self.entry(reference));
        mark(&mut map, "refuses", self.refuses(method.body(&self.ast)));
        set(&mut map, "params", Value::Array(params));
        if let Some(rendered) = method
            .returns
            .and_then(|ty| self.ty_of(Some(ty), &ctx).render(&self.types))
        {
            set(&mut map, "returns", json!(rendered));
        }
        let written = method.params.iter().map(|param| param.ty).chain([method.returns]);
        let written = written.map(|ty| ty.map_or_default(|ty| text::written_text(&self.ast, ty)));
        let generics = written.collect::<Vec<_>>().join(";");
        if generics.contains('<') {
            set(&mut map, "generics", json!(generics));
        }
        if let Some(forward) = self.forward(reference, &ctx) {
            set(&mut map, "forward", forward);
        }
        self.put_body(&mut map, reference, &body);
        Value::Object(map)
    }

    fn put_body(&self, map: &mut Map<String, Value>, reference: MethodRef, body: &Body) {
        let method = self.method(reference);
        let calls = body.calls.iter().map(|call| self.call_facts(call)).collect();
        set(map, "calls", Value::Array(calls));
        let uses = body
            .uses
            .iter()
            .map(|(index, one)| self.use_facts(*index, one))
            .collect();
        set(map, "paramUses", Value::Array(uses));
        if !body.own_fields.is_empty() {
            set(map, "ownFields", json!(body.own_fields));
        }
        let returned = if method.tree.is_none() {
            &method.accessor_field
        } else {
            &body.returns_field
        };
        if let Some(field) = returned {
            set(map, "returnsField", json!(field));
        }
        set(map, "decisions", Value::Array(body.decisions.clone()));
        let reads = body.reads.iter().map(|(_, read)| {
            let mut one = Map::new();
            set(&mut one, "type", json!(self.types[read.ty].id));
            set(&mut one, "fields", json!(read.fields));
            if !read.decided.is_empty() {
                set(&mut one, "decided", json!(read.decided));
            }
            set(&mut one, "line", json!(read.line));
            Value::Object(one)
        });
        set(map, "reads", Value::Array(reads.collect()));
        let mut references: Vec<&str> = body.references.iter().map(|to| self.method(*to).id.as_str()).collect();
        references.sort_unstable();
        references.dedup();
        if !references.is_empty() {
            set(map, "references", json!(references));
        }
    }

    fn call_facts(&self, call: &CallFact) -> Value {
        let mut map = Map::new();
        set(&mut map, "target", json!(self.method(call.target).id));
        set(&mut map, "line", json!(call.line));
        mark(&mut map, "cleanup", call.cleanup);
        if !call.branch.is_empty() {
            set(&mut map, "branch", json!(call.branch));
        }
        if let Some(how) = &call.mutation {
            set(&mut map, "mutation", json!(how));
        }
        if let Some(receiver) = &call.receiver {
            set(&mut map, "receiver", json!(receiver));
            if let Some(statement) = &call.statement {
                set(&mut map, "statement", json!(statement));
            }
        }
        Value::Object(map)
    }

    fn use_facts(&self, index: usize, one: &Use) -> Value {
        let mut map = Map::new();
        set(&mut map, "param", json!(index));
        set(&mut map, "fields", json!(one.fields));
        let forwards = one
            .forwards
            .iter()
            .map(|(target, position)| json!({ "target": self.method(*target).id, "position": position }));
        set(&mut map, "forwards", Value::Array(forwards.collect()));
        mark(&mut map, "opaque", one.opaque);
        Value::Object(map)
    }

    /// The one call that a method's body makes with its own parameters, when that is all the body does.
    fn forward(&self, reference: MethodRef, ctx: &Ctx) -> Option<Value> {
        let method = self.method(reference);
        if method.is_constructor() {
            return None;
        }
        let Kind::Block(statements) = self.ast.kind(method.body(&self.ast)?) else {
            return None;
        };
        let [only] = statements[..] else { return None };
        let void = method.returns_void(&self.ast);
        let expression = match self.ast.kind(only) {
            Kind::Return(value) if !void => (*value)?,
            Kind::Statement(expression) if void => *expression,
            _ => return None,
        };
        let call = self.ast.unparen(expression);
        let Kind::Invoke { select, arguments, .. } = self.ast.kind(call) else {
            return None;
        };
        let target = self.resolve(call, ctx)?.target;
        let indices: Vec<i64> = arguments
            .iter()
            .map(|argument| self.parameter_index(reference, *argument))
            .collect();
        let chained = matches!(self.ast.kind(*select), Kind::Select(base, _)
            if matches!(self.ast.kind(self.ast.unwrap(*base)), Kind::Invoke { .. }));
        if if indices.is_empty() {
            chained
        } else {
            indices.iter().all(|index| *index < 0)
        } {
            return None;
        }
        Some(json!({ "target": self.method(target).id, "arguments": indices, "returned": !void }))
    }

    fn parameter_index(&self, reference: MethodRef, argument: Id) -> i64 {
        let Kind::Identifier(name) = self.ast.kind(self.ast.unparen(argument)) else {
            return -1;
        };
        let params = &self.method(reference).params;
        params
            .iter()
            .position(|param| param.name == *name)
            .map_or(-1, |index| index as i64)
    }

    /// A body that only throws "not supported".
    fn refuses(&self, body: Option<Id>) -> bool {
        let Some(Kind::Block(statements)) = body.map(|body| self.ast.kind(body)) else {
            return false;
        };
        let [only] = statements[..] else { return false };
        let Kind::Throw(thrown) = self.ast.kind(only) else {
            return false;
        };
        let Kind::NewClass { ty, .. } = self.ast.kind(self.ast.unparen(*thrown)) else {
            return false;
        };
        let name = text::type_text(&self.ast, *ty);
        let simple = name.rsplit('.').next().unwrap_or("");
        matches!(simple, "UnsupportedOperationException" | "NotImplementedException")
    }
}
