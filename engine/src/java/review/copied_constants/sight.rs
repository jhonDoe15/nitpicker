//! Which constants a test file can name, and by which names.
use super::constants::Constant;
use crate::java::members::ImportEntry;

pub struct Viewer<'v> {
    pub kotlin: bool,
    pub package: &'v str,
    pub imports: &'v [ImportEntry],
}

impl<'v> Viewer<'v> {
    fn imports_name(&self, name: &str) -> bool {
        self.imports
            .iter()
            .any(|import| !import.wildcard && import.path == name)
    }

    fn imports_all_of(&self, owner: &str) -> bool {
        self.imports
            .iter()
            .any(|import| import.wildcard && import.path == owner)
    }

    /// The names by which the file can write the types around a constant.
    pub fn owner_names<'n>(&self, constant: &'n Constant) -> Vec<&'n str>
    where
        'v: 'n,
    {
        let mut names = Vec::new();
        let mut outer = constant.package.clone();
        for (depth, name) in constant.owner.as_deref().unwrap_or("").split('.').enumerate() {
            let qualified = format!("{outer}.{name}");
            let beside = depth == 0 && self.package == constant.package;
            if beside || self.imports_name(&qualified) || self.imports_all_of(&outer) {
                names.push(name);
            }
            let renamed = self.imports.iter().filter(|import| import.path == qualified);
            names.extend(renamed.filter_map(|import| import.alias.as_deref()));
            outer = qualified;
        }
        names
    }

    fn member_import(&self, prefix: &str, name: &str) -> Option<&'v ImportEntry> {
        self.imports.iter().find(|import| {
            if import.wildcard {
                import.path == prefix
            } else {
                import.path.strip_prefix(prefix).and_then(|rest| rest.strip_prefix('.')) == Some(name)
            }
        })
    }

    /// The names by which the file can write a constant itself, if it sees it. `names_type` tells whether the file
    /// writes the name of a type.
    pub fn mentions<'n>(&self, constant: &'n Constant, names_type: impl Fn(&str) -> bool) -> Option<Vec<&'n str>>
    where
        'v: 'n,
    {
        let (import, visible) = match &constant.owner {
            None if !self.kotlin => return None,
            None => (
                self.member_import(&constant.package, constant.name),
                self.package == constant.package,
            ),
            Some(owner) => {
                let import = self.member_import(&format!("{}.{owner}", constant.package), constant.name);
                let named = import.is_none() && self.owner_names(constant).into_iter().any(names_type);
                (import, named)
            }
        };
        if import.is_none() && !visible {
            return None;
        }
        let alias = import.and_then(|import| import.alias.as_deref());
        Some([Some(constant.name), alias].into_iter().flatten().collect())
    }
}
