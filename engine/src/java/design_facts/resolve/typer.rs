//! The type of an expression where it stands.
use super::{FieldRef, MethodRef, Project, Site};
use crate::java::design_facts::ast::{Id, Kind, Literal, text};
use crate::java::design_facts::model::Ty;
use std::collections::{HashMap, HashSet};

/// A local variable or parameter: `key` tells apart two of one name.
pub(crate) struct Local {
    pub key: String,
    pub ty: Ty,
    pub param: Option<usize>,
    pub depth: usize,
}

/// The scopes of a method body.
pub(crate) struct Ctx<'p> {
    pub owner: usize,
    pub unit: usize,
    pub type_vars: &'p HashSet<String>,
    pub method: Option<MethodRef>,
    pub closures: usize,
    pub conditions: usize,
    pub class_depth: usize,
    pub locals: Vec<Local>,
    pub scopes: Vec<HashMap<String, usize>>,
    declarations: HashMap<String, usize>,
}

impl<'p> Ctx<'p> {
    pub(crate) fn new(project: &'p Project, owner: usize, type_vars: &'p HashSet<String>) -> Ctx<'p> {
        Ctx {
            owner,
            unit: project.types[owner].unit,
            type_vars,
            method: None,
            closures: 0,
            conditions: 0,
            class_depth: 0,
            locals: Vec::new(),
            scopes: vec![HashMap::new()],
            declarations: HashMap::new(),
        }
    }

    pub(crate) fn site(&self) -> Site<'p> {
        Site {
            owner: Some(self.owner),
            unit: self.unit,
            type_vars: Some(self.type_vars),
        }
    }

    pub(crate) fn push(&mut self) {
        self.scopes.push(HashMap::new());
    }

    pub(crate) fn pop(&mut self) {
        self.scopes.pop();
    }

    pub(crate) fn lookup(&self, name: &str) -> Option<usize> {
        self.scopes.iter().rev().find_map(|scope| scope.get(name)).copied()
    }

    pub(crate) fn local(&self, name: &str) -> Option<&Local> {
        self.lookup(name).map(|at| &self.locals[at])
    }

    pub(crate) fn declare_parameter(&mut self, name: &str, ty: Ty, param: usize) {
        self.add(name, ty, Some(param));
    }

    /// A second declaration of a name in the same class forgets what the name was.
    pub(crate) fn declare(&mut self, name: &str, ty: Ty) {
        match self.lookup(name) {
            Some(at) if self.locals[at].depth == self.class_depth => self.locals[at].ty = Ty::Unknown,
            _ => self.add(name, ty, None),
        }
    }

    fn add(&mut self, name: &str, ty: Ty, param: Option<usize>) {
        let ordinal = self.declarations.entry(name.to_string()).or_insert(0);
        *ordinal += 1;
        let key = if *ordinal == 1 {
            name.to_string()
        } else {
            format!("{name}#{ordinal}")
        };
        let at = self.locals.len();
        self.locals.push(Local {
            key,
            ty,
            param,
            depth: self.class_depth,
        });
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.to_string(), at);
        }
    }
}

impl Project<'_> {
    /// The type a written type names where `ctx` stands.
    pub(crate) fn ty_of(&self, written: Option<Id>, ctx: &Ctx) -> Ty {
        let Some(written) = written else {
            return Ty::Unknown;
        };
        if matches!(self.ast.kind(written), Kind::Identifier(word) if word == "var") {
            return Ty::Unknown;
        }
        match self.ast.kind(written) {
            Kind::Primitive(_) | Kind::ArrayType(_) => Ty::Text(text::type_text(&self.ast, written)),
            _ => match self.resolve_tree(Some(written), ctx.site()) {
                Some(found) => Ty::Project(found),
                None => Ty::Text(text::type_text(&self.ast, written)),
            },
        }
    }

    /// The type a written type names in the declarations of a type.
    pub(crate) fn declared(&self, written: Option<Id>, owner: usize, type_vars: &HashSet<String>) -> Ty {
        self.ty_of(written, &Ctx::new(self, owner, type_vars))
    }

    pub(crate) fn type_of(&self, tree: Option<Id>, ctx: &Ctx) -> Ty {
        let Some(tree) = tree else { return Ty::Unknown };
        let expression = self.ast.unparen(tree);
        match self.ast.kind(expression) {
            Kind::Identifier(name) => self.identifier_type(name, ctx),
            Kind::Select(base, name) => self.select_type(self.ast.unparen(*base), name, ctx),
            Kind::Invoke { .. } => self.return_type(self.resolve(expression, ctx).map(|found| found.target)),
            Kind::NewClass { ty, .. } => self.ty_of(Some(*ty), ctx),
            Kind::Cast(ty, _) => self.ty_of(Some(*ty), ctx),
            Kind::Assign(variable, _) | Kind::Compound(variable, _) => self.type_of(Some(*variable), ctx),
            Kind::Conditional(_, yes, no) => {
                let (left, right) = (self.type_of(Some(*yes), ctx), self.type_of(Some(*no), ctx));
                if left == right { left } else { Ty::Unknown }
            }
            Kind::Literal(Literal::Text(_)) => Ty::Text("String".to_string()),
            _ => Ty::Unknown,
        }
    }

    fn return_type(&self, target: Option<MethodRef>) -> Ty {
        let Some(target) = target else {
            return Ty::Unknown;
        };
        let method = self.method(target);
        self.declared(method.returns, target.owner, &method.type_vars)
    }

    fn identifier_type(&self, name: &str, ctx: &Ctx) -> Ty {
        match name {
            "this" => Ty::Project(ctx.owner),
            "super" => self.superclass(ctx.owner).map_or(Ty::Unknown, Ty::Project),
            _ => match ctx.local(name) {
                Some(local) => local.ty.clone(),
                None => self.field_type(self.bare_field(name, ctx.owner)),
            },
        }
    }

    pub(crate) fn field_type(&self, field: Option<FieldRef>) -> Ty {
        let Some(field) = field else {
            return Ty::Unknown;
        };
        let written = self.ast.variable(self.field_tree(field)).ty;
        self.declared(written, field.owner, &HashSet::new())
    }

    fn select_type(&self, base: Id, name: &str, ctx: &Ctx) -> Ty {
        let named = if text::is_this(&self.ast, base) {
            None
        } else {
            self.type_name_of(base, ctx)
        };
        if let Some(named) = named
            && self.types[named].cases.iter().any(|case| case == name)
        {
            return Ty::Project(named);
        }
        if let Some(field) = self.selected_field(base, name, ctx) {
            return self.field_type(Some(field));
        }
        if name == "length" && self.type_of(Some(base), ctx).is_array() {
            return Ty::Text("int".to_string());
        }
        Ty::Unknown
    }

    pub(crate) fn selected_field(&self, base: Id, name: &str, ctx: &Ctx) -> Option<FieldRef> {
        let base = self.ast.unparen(base);
        if text::is_this(&self.ast, base) {
            return self.field(ctx.owner, name);
        }
        let owner = match self.type_name_of(base, ctx) {
            Some(named) => Some(named),
            None => self.type_of(Some(base), ctx).project(),
        };
        self.field(owner?, name)
    }

    /// The type that a dotted name names, when its first name is no variable.
    pub(crate) fn type_name_of(&self, tree: Id, ctx: &Ctx) -> Option<usize> {
        let names = text::segments(&self.ast, self.ast.unparen(tree))?;
        let first = names.first()?;
        if ctx.lookup(first).is_some() || self.bare_field(first, ctx.owner).is_some() {
            return None;
        }
        self.resolve_qualified(&names, ctx.site())
    }

    /// The name under which a receiver is one object: a local, `this` or a field of this object.
    pub(crate) fn key_of(&self, tree: Id, ctx: &Ctx) -> Option<String> {
        let expression = self.ast.unwrap(tree);
        match self.ast.kind(expression) {
            Kind::Identifier(name) if name == "this" => Some(name.clone()),
            Kind::Identifier(name) => match ctx.local(name) {
                Some(local) => Some(local.key.clone()),
                None => {
                    let field = self.bare_field(name, ctx.owner)?;
                    self.chain(ctx.owner)
                        .contains(&field.owner)
                        .then(|| format!("this.{name}"))
                }
            },
            Kind::Select(base, name) => {
                let own = text::is_this(&self.ast, self.ast.unparen(*base)) && self.field(ctx.owner, name).is_some();
                own.then(|| format!("this.{name}"))
            }
            _ => None,
        }
    }

    /// The field an expression reads: a field by name, or through a method that only returns it.
    pub(crate) fn field_ref(&self, tree: Id, ctx: &Ctx) -> Option<FieldRef> {
        let expression = self.ast.unparen(tree);
        match self.ast.kind(expression) {
            Kind::Identifier(name) => {
                if ctx.lookup(name).is_some() {
                    None
                } else {
                    self.bare_field(name, ctx.owner)
                }
            }
            Kind::Invoke { .. } => {
                let target = self.resolve(expression, ctx)?.target;
                let accessed = self.method(target).accessor_field.as_deref()?;
                self.field(target.owner, accessed)
            }
            Kind::Select(base, name) => self.selected_field(*base, name, ctx),
            _ => None,
        }
    }

    /// A final field of a class or interface that no equality compares: asking it is not reading its state.
    pub(crate) fn is_collaborator(&self, field: FieldRef) -> bool {
        if !self.is_final(field) {
            return false;
        }
        let Some(ty) = self.field_type(Some(field)).project() else {
            return false;
        };
        matches!(self.types[ty].design_kind, "class" | "interface")
            && !self.chain(ty).into_iter().any(|member| self.defines_equality(member))
    }
}
