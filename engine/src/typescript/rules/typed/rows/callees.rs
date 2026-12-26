//! What the existence suggestions ask about a query: the ORM family of the called method's declaration, the class
//! that declares it, whether the receiver has a method, and the plain field a Prisma row is selected by.
use crate::engine::encoding::read_typescript;
use crate::typescript::rules::query_rows::calls::orm_family_of;
use crate::typescript::rules::typed::types::{Types, is_declaration_file};
use crate::typescript::types::nodes::parse_handle;
use crate::typescript::types::server::{Symbol, Type};
use crate::typescript::types::tables::{kind, type_flags};
use regex::Regex;
use serde_json::json;
use std::borrow::Cow;
use std::path::Path;
use std::sync::LazyLock;

pub const PRISMA: &str = "prisma";
const PRIMARY: &str = "id";
const SCALARS: u32 =
    type_flags::STRING_LIKE | type_flags::NUMBER_LIKE | type_flags::BOOLEAN_LIKE | type_flags::BIG_INT_LIKE;
static IDENTIFIER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z_$][A-Za-z0-9_$]*$").expect("pattern"));

impl Types {
    /// `calleeFamily`: the ORM family of the package that declares the signature the call resolves to.
    pub fn callee_family(&mut self, start: u32, end: u32) -> Option<&'static str> {
        let declaration = self.resolved_declaration(kind::CALL_EXPRESSION, start, end)?;
        let (_, _, path) = parse_handle(&declaration)?;
        let path = path.to_string();
        let name = self.declaring_package(&path)?;
        if super::PRISMA_PACKAGES.contains(&name.as_str()) {
            Some(PRISMA)
        } else {
            orm_family_of(&name)
        }
    }

    /// The name of the class declaration that declares the signature the call resolves to.
    fn callee_class(&mut self, start: u32, end: u32) -> Option<String> {
        let declaration = self.resolved_declaration(kind::CALL_EXPRESSION, start, end)?;
        let (index, _, path) = parse_handle(&declaration)?;
        let table = self.session.table(path);
        let table = self.answered(table.map(Some))?;
        let owner = table
            .parent(index)
            .filter(|owner| table.kind(*owner) == kind::CLASS_DECLARATION)?;
        table
            .child(owner, "name")
            .and_then(|name| table.text(name).map(Cow::into_owned))
    }

    /// `ownerIndex`: which argument of a TypeORM finder holds its options, by the class that declares the finder.
    pub fn finder_index(&mut self, start: u32, end: u32) -> Option<usize> {
        match self.callee_class(start, end)?.as_str() {
            "Repository" => Some(0),
            "EntityManager" => Some(1),
            _ => None,
        }
    }

    /// `projectMentions`: a source file of the project has one of the texts, or the project is not known.
    pub fn project_mentions(&mut self, texts: &[&str]) -> bool {
        if !self.asks_types() {
            return true;
        }
        let key = format!("project mentions {}", texts.join("|"));
        if let Some(known) = self.kept.get(&key) {
            return *known;
        }
        let mentioned = self
            .program_files()
            .iter()
            .filter(|file| !is_declaration_file(file) && !file.contains("/node_modules/"))
            .filter_map(|file| read_typescript(Path::new(file)).ok())
            .any(|text| texts.iter().any(|token| text.contains(token)));
        self.kept.insert(key, mentioned);
        mentioned
    }

    /// `hasProperty`: the non-nullable type of the node with this extent has a property of this name.
    pub fn has_property_at(&mut self, start: u32, end: u32, name: &str) -> bool {
        let Some(found) = self.type_at(start, end) else {
            return false;
        };
        let Some(kind) = self.non_nullable(&found) else {
            return false;
        };
        self.property(&kind, name).is_some()
    }

    fn members_of(&mut self, kind: &Type) -> Vec<Type> {
        if kind.flags & type_flags::UNION == 0 {
            vec![kind.clone()]
        } else {
            self.parts(kind).to_vec()
        }
    }

    fn is_scalar(&mut self, kind: &Type) -> bool {
        self.members_of(kind)
            .iter()
            .all(|part| part.flags & SCALARS != 0 || self.symbol(part).is_some_and(|symbol| symbol.name == "Date"))
    }

    fn is_nullable(&mut self, kind: &Type) -> bool {
        self.members_of(kind)
            .iter()
            .any(|part| part.flags & (type_flags::NULL | type_flags::UNDEFINED) != 0)
    }

    fn type_of_symbol_at(&mut self, symbol: &Symbol, location: &str) -> Option<Type> {
        let found: Result<Option<Type>, String> = self.session.ask(
            "getTypeOfSymbolAtLocation",
            json!({ "symbol": symbol.id, "location": location }),
        );
        self.answered(found)
    }

    /// `rowFieldOf`: `id`, or else the first property of the awaited row that is a plain name with a scalar,
    /// never-empty type; `None` for a union or loose row type.
    pub fn row_field(&mut self, start: u32, end: u32) -> Option<String> {
        let handle = self.handle_at(Some(kind::AWAIT_EXPRESSION), start, end)?;
        let Some(found) = self.type_at_handle(&handle) else {
            self.refuse("no type for an awaited row");
            return None;
        };
        let row = self.non_nullable(&found)?;
        if row.flags & (type_flags::UNION | type_flags::ANY | type_flags::UNKNOWN) != 0 {
            return None;
        }
        let mut scalars = Vec::new();
        for symbol in self
            .properties(&row)
            .into_iter()
            .filter(|symbol| IDENTIFIER.is_match(&symbol.name))
        {
            let Some(kind) = self.type_of_symbol_at(&symbol, &handle) else {
                continue;
            };
            if !self.is_nullable(&kind) && self.is_scalar(&kind) {
                scalars.push(symbol.name);
            }
        }
        if scalars.iter().any(|name| name == PRIMARY) {
            Some(PRIMARY.to_string())
        } else {
            scalars.into_iter().next()
        }
    }
}
