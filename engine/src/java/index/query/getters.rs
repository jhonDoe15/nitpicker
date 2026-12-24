use super::{Answer, User, View};
use crate::java::index::summary::Symbol;

const DECLARES_NO_GETTER: [&str; 9] = [
    "java/lang/Object",
    "java/lang/Record",
    "java/lang/Cloneable",
    "java/lang/Comparable",
    "java/io/Serializable",
    "org/springframework/validation/Validator",
    "org/springframework/beans/factory/InitializingBean",
    "org/springframework/beans/factory/DisposableBean",
    "org/springframework/context/EnvironmentAware",
];

impl View<'_> {
    pub fn whole(&self) -> bool {
        self.blind.is_empty()
    }

    pub fn ancestors(&self, name: Symbol) -> Vec<Symbol> {
        self.above(name)
    }

    pub fn only_known_parents(&self, name: Symbol) -> bool {
        let known = |parent: &Symbol| {
            self.type_of(*parent).is_some() || DECLARES_NO_GETTER.contains(&self.index.names.text(*parent))
        };
        self.above(name).iter().all(known)
    }

    pub fn direct_users(&self, method: Symbol) -> Answer<&[User]> {
        self.answer(method, self.users.get(&method).map_or(&[][..], Vec::as_slice))
    }

    pub fn getter_users(&self, getter: Symbol) -> Answer<&[User]> {
        let Some(owner) = self.owner_of(getter) else { return self.users(getter) };
        if !self.only_known_parents(owner) {
            return Answer::Unknown("it may override a method outside the build".into());
        }
        self.answer(getter, self.users.get(&getter).map_or(&[][..], Vec::as_slice))
    }
}
