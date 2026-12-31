//! The variables, parameters and types that declarations hold.
use super::Ctx;
use crate::java::pmd::coded::design::paths::camel_word;

impl Ctx<'_, '_, '_> {
    /// All nodes of some kinds, in document order.
    pub fn all_of(&self, names: &[&str]) -> Vec<u32> {
        let mut found: Vec<u32> = names.iter().flat_map(|name| self.all(name).iter().copied()).collect();
        found.sort_unstable();
        found
    }

    /// The `VariableId`s that a field or a local variable declaration declares.
    pub fn declared_variables(&self, declaration: u32) -> impl Iterator<Item = u32> + '_ {
        self.kids_named(declaration, "VariableDeclarator")
            .filter_map(|declarator| self.kid(declarator, "VariableId"))
    }

    /// The formal parameters of a method or constructor.
    pub fn formal_parameters(&self, executable: u32) -> impl Iterator<Item = u32> + '_ {
        let list = self.kid(executable, "FormalParameters");
        list.into_iter()
            .flat_map(|list| self.kids_named(list, "FormalParameter"))
    }

    /// The type written in a field declaration or a formal parameter.
    pub fn declared_type(&self, declaration: u32) -> Option<u32> {
        self.kids(declaration)
            .iter()
            .copied()
            .find(|kid| !matches!(self.name(*kid), "ModifierList" | "VariableId" | "VariableDeclarator"))
    }

    /// PMD's `JavaRuleUtil.isGetterOrSetter`: a method that by its name and signature reads or writes a field.
    pub fn is_getter_or_setter(&self, method: u32) -> bool {
        let is_getter = self.arity(method) == 0 && !self.is_void(method);
        if !is_getter && !(self.arity(method) == 1 && self.is_void(method)) {
            return false;
        }
        let name = self.text(method, "Name");
        let returns_boolean = || {
            let written = self.kid(method, "PrimitiveType");
            written.is_some_and(|written| self.text(written, "Kind") == "boolean")
        };
        let field = if camel_word(&name, if is_getter { "get" } else { "set" }) {
            &name[3..]
        } else if is_getter && camel_word(&name, "is") && returns_boolean() {
            &name[2..]
        } else {
            &name
        };
        self.enclosing_type(method)
            .is_some_and(|owner| self.has_field(owner, field))
    }

    /// PMD's `JavaAstUtils.hasField`: case and the prefixes `m_` and `_` of a field make no difference.
    fn has_field(&self, declaration: u32, wanted: &str) -> bool {
        let fields = self.declarations(declaration, "FieldDeclaration").into_iter();
        let mut named: Vec<u32> = fields.flat_map(|field| self.declared_variables(field)).collect();
        let constants = self.declarations(declaration, "EnumConstant").into_iter();
        let components = self.kid(declaration, "RecordComponentList");
        let components = components.into_iter().flat_map(|list| self.kids(list).iter().copied());
        named.extend(
            constants
                .chain(components)
                .filter_map(|owner| self.kid(owner, "VariableId")),
        );
        named.into_iter().any(|variable| {
            let name = self.text(variable, "Name");
            let bare = name.strip_prefix("m_").or_else(|| name.strip_prefix('_'));
            bare.unwrap_or(&name).to_lowercase() == wanted.to_lowercase()
        })
    }
}
