use super::{Answer, User, View};
use crate::java::index::summary::{Symbol, Type};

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

impl<'a> View<'a> {
    pub fn module_of(&self, symbol: Symbol) -> Option<&'a str> {
        self.types
            .get(&self.owner_of(symbol)?)
            .copied()
            .flatten()
            .map(|(module, _)| module)
    }

    pub fn type_around(&self, symbol: Symbol) -> Option<&'a Type> {
        self.type_of(self.owner_of(symbol)?)
    }

    pub fn files_naming(&self, word: &str) -> Vec<&'a str> {
        let files = self.index.names.find(word).and_then(|word| self.mentions.get(&word));
        files
            .into_iter()
            .flatten()
            .map(|(file, _)| self.index.names.text(*file))
            .collect()
    }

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
        let Some(owner) = self.owner_of(getter) else {
            return self.users(getter);
        };
        if !self.only_known_parents(owner) {
            return Answer::Unknown("it may override a method outside the build".into());
        }
        self.answer(getter, self.users.get(&getter).map_or(&[][..], Vec::as_slice))
    }
}
