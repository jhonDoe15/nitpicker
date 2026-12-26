//! The variables, parameters and types that declarations hold.
use super::Ctx;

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
}
