//! The constants of production code that hold one literal, and which of them a file can name.
use super::values::{Literal, initializer_value};
use crate::java::members::{Found, ImportEntry, Layout, MemberNames, Nested, read_header, top_level};
use crate::java::tokens::tokenize;

pub struct Constant<'a> {
    pub name: &'a str,
    /// The type that declares it, nested types written `Outer.Inner`; none for a top-level Kotlin constant.
    pub owner: Option<String>,
    pub package: String,
    pub file: &'a str,
    pub value: Literal<'a>,
}

impl Constant<'_> {
    pub fn display_name(&self) -> String {
        match &self.owner {
            Some(owner) => format!("{owner}.{}", self.name),
            None => self.name.to_string(),
        }
    }
}

/// Whether a name is written as constants are: capitals and digits in words split by single underscores.
fn is_constant_name(name: &str) -> bool {
    name.len() >= 2
        && name.starts_with(|first: char| first.is_ascii_uppercase())
        && name.split('_').all(|word| {
            !word.is_empty()
                && word
                    .bytes()
                    .all(|letter| letter.is_ascii_uppercase() || letter.is_ascii_digit())
        })
}

fn value_of<'a>(layout: &Layout<'_, 'a>, found: &Found) -> Option<Literal<'a>> {
    if found.kind != Some("const") || found.info.has("private") || !is_constant_name(found.name) {
        return None;
    }
    let tokens = &layout.tokens[found.member.start..found.member.end];
    let assign = tokens.iter().position(|token| token.text == "=")?;
    let end = tokens.len() - usize::from(tokens.last().is_some_and(|token| token.text == ";"));
    let texts: Vec<&str> = tokens
        .get(assign + 1..end)?
        .iter()
        .take(3)
        .map(|token| token.text)
        .collect();
    initializer_value(&texts, layout.kotlin)
}

/// The constants of one file, those of nested types too.
pub fn constants_of<'a>(file: &'a str, text: &'a str, kotlin: bool) -> Vec<Constant<'a>> {
    let tokens = tokenize(text, kotlin);
    let layout = Layout::new(&tokens, kotlin);
    let header = read_header(&layout);
    top_level(&layout, &mut MemberNames::default(), header.end, Nested::Read)
        .into_iter()
        .filter_map(|found| {
            let value = value_of(&layout, &found)?;
            Some(Constant {
                name: found.name,
                owner: found.owner,
                package: header.package_name.clone(),
                file,
                value,
            })
        })
        .collect()
}

/// A file that looks at constants of others.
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
