//! The type arguments that the classes around an inner class have where it is named.
use super::{Ctx, TYPE_DECLARATIONS};
use crate::java::types::model::{Type, flag};

impl Ctx<'_, '_, '_> {
    /// What the classes around an inner class stand for in a written type; nothing for a class that needs
    /// none and for raw ones.
    pub fn outer_arguments(&self, written: u32, class: &str) -> Option<String> {
        let qualifier = self
            .kids(written)
            .iter()
            .copied()
            .find(|kid| self.is(*kid, "ClassType"));
        let Some(qualifier) = qualifier else {
            return self.outer_arguments_here(written, class);
        };
        let outer = self.instance_class(class)?;
        let further = self.outer_arguments(qualifier, outer).unwrap_or_default();
        let arguments = self.seen_as(&self.symbolic_type(qualifier)?, outer)?;
        Some(further + &arguments).filter(|arguments| !arguments.is_empty())
    }

    /// The same for an inner class that is named without the class around it.
    pub fn outer_arguments_here(&self, node: u32, class: &str) -> Option<String> {
        let outer = self.instance_class(class)?;
        let mut declarations = self
            .ancestors(node)
            .filter(|node| TYPE_DECLARATIONS.contains(&self.name(*node)));
        let (declaration, arguments) = declarations
            .find_map(|declaration| Some((declaration, self.seen_as(&self.own_type(declaration)?, outer)?)))?;
        let further = self.outer_arguments_here(declaration, outer).unwrap_or_default();
        Some(further + &arguments).filter(|arguments| !arguments.is_empty())
    }

    /// The class whose instance an inner class belongs to.
    fn instance_class<'c>(&self, class: &'c str) -> Option<&'c str> {
        let index = self.machine.resolver.index;
        let info = index.get(class)?;
        let is_static = info.is_interface || info.flags & (flag::STATIC | flag::ENUM | flag::RECORD) != 0;
        let (outer, _) = class.rsplit_once('.').filter(|_| !is_static)?;
        (!index.get(outer)?.is_interface).then_some(outer)
    }

    fn seen_as(&self, kind: &Type, outer: &str) -> Option<String> {
        let arguments = self.machine.resolver.index.arguments_as(kind, outer)?;
        Some(if arguments.is_empty() {
            String::new()
        } else {
            format!("{arguments:?}")
        })
    }

    fn own_type(&self, declaration: u32) -> Option<Type> {
        let name = self.class_name(declaration)?;
        let parameters = self.machine.resolver.index.get(&name)?.type_parameters.iter();
        let parameters = parameters
            .map(|(parameter, _)| Type::Variable(parameter.clone()))
            .collect();
        Some(Type::Class(name, parameters))
    }
}
