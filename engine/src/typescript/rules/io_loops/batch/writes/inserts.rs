//! `insertSuggestion`: a TypeORM `insert(row)` or Prisma `create({ data })` per item becomes one `insert` or
//! `createMany` per chunk of 100 rows, when the row is plain data built from the item and the database takes it.
use super::{Chunking, WriteSite};
use crate::typescript::rules::io_loops::batch::lookups::plan::{key_of, plain_property, value_of};
use crate::typescript::rules::io_loops::batch::lookups::{extends_client, has_no_middleware};
use crate::typescript::rules::io_loops::batch::loops::invariants::{PLAIN_KINDS, is_invariant};
use crate::typescript::rules::io_loops::batch::orm::Orm;
use crate::typescript::rules::io_loops::batch::orm::prisma::{is_scalar_field, prisma_schema};
use crate::typescript::rules::io_loops::batch::orm::project_files::{
    is_at_least, is_modern_typeorm, project_dependencies,
};
use crate::typescript::rules::io_loops::batch::text::spliced;
use crate::typescript::rules::io_loops::batch::{Ask, Batch};
use crate::typescript::rules::support::fixes::Edit;
use crate::typescript::rules::support::view::Node;

const INSERT_CHUNK: u32 = 100;
const CREATE_MANY_MAJOR: u64 = 4;
const PROVIDERS: [&str; 2] = ["postgresql", "mysql"];
const SUPPORTED_DRIVERS: [&str; 4] = ["pg", "mysql", "mysql2", "mariadb"];
const UNSUPPORTED_DRIVERS: [&str; 14] = [
    "sqlite3",
    "better-sqlite3",
    "sql.js",
    "sqlite",
    "expo-sqlite",
    "react-native-sqlite-storage",
    "cordova-sqlite-storage",
    "@sqlite.org/sqlite-wasm",
    "mssql",
    "tedious",
    "oracledb",
    "@sap/hana-client",
    "hdb-pool",
    "mongodb",
];
const EXTRA_KINDS: [&str; 4] = [
    "ConditionalExpression",
    "ChainExpression",
    "CallExpression",
    "NewExpression",
];

fn is_supported_driver(file: &str) -> bool {
    let dependencies = project_dependencies(file);
    SUPPORTED_DRIVERS.iter().any(|name| dependencies.contains(*name))
        && !UNSUPPORTED_DRIVERS.iter().any(|name| dependencies.contains(*name))
}

impl<'v> Ask<'_, '_, 'v> {
    fn is_allowed(&mut self, node: Node) -> Option<bool> {
        if !PLAIN_KINDS.contains(&node.kind()) && !EXTRA_KINDS.contains(&node.kind()) {
            return Some(false);
        }
        match node.kind() {
            "UnaryExpression" => Some(node.text("operator").as_deref() != Some("delete")),
            "Property" => {
                Some(node.text("kind").as_deref() == Some("init") && !node.flag("computed") && !node.flag("method"))
            }
            "CallExpression" => Some(!self.has_effects(node)?),
            _ => Some(true),
        }
    }

    /// `isRowData`; `None` when the compiler refused.
    fn is_row_data(&mut self, site: &WriteSite<'_, 'v>, data: Node) -> Option<bool> {
        let mut repeated = site.repeated.clone();
        repeated.except = Some(site.found.item.clone());
        for node in data.descendants() {
            let stable = !node.is("Identifier") || is_invariant(self.scopes, node, &repeated);
            if !self.is_allowed(node)? || !stable {
                return Some(false);
            }
        }
        Some(true)
    }

    fn typeorm_insert(&mut self, site: &WriteSite<'_, 'v>) -> Option<String> {
        let arguments = site.call.list("arguments");
        let data = arguments.first().copied().flatten().filter(|_| arguments.len() == 1)?;
        let fits = site.orm.orm == Orm::Typeorm
            && site.orm.method == "insert"
            && !data.is("SpreadElement")
            && !data.is("ArrayExpression")
            && is_modern_typeorm(site.orm.version.as_deref())
            && is_supported_driver(self.context.file.path)
            && !self.types.borrow_mut().has_array_type(data)
            && self.is_row_data(site, data)?;
        if !fits {
            return None;
        }
        let item = site.found.item.as_str();
        let direct = data.is("Identifier") && data.name().as_deref() == Some(item);
        let text = self.source(data);
        let body = if data.is("ObjectExpression") {
            format!("({text})")
        } else {
            text.to_string()
        };
        Some(if direct {
            String::new()
        } else {
            format!(".map(({item}) => {body})")
        })
    }

    fn is_scalar_data(&self, site: &WriteSite<'_, 'v>, data: Node) -> bool {
        let schema = prisma_schema(&site.orm.declaration_file);
        let fields = schema
            .as_ref()
            .zip(site.orm.model.as_ref())
            .and_then(|(schema, model)| schema.models.get(model));
        let (Some(schema), Some(fields)) = (schema.as_ref(), fields) else {
            return false;
        };
        let properties = data.nodes("properties");
        !properties.is_empty()
            && properties.iter().all(|property| {
                plain_property(*property)
                    && fields
                        .get(&key_of(*property))
                        .is_some_and(|field| is_scalar_field(schema, field))
            })
    }

    fn prisma_insert(&mut self, site: &WriteSite<'_, 'v>) -> Option<(Node<'v>, Node<'v>)> {
        let arguments = site.call.list("arguments");
        let argument = arguments
            .first()
            .copied()
            .flatten()
            .filter(|argument| arguments.len() == 1 && argument.is("ObjectExpression"))?;
        let data = value_of(argument, "data").filter(|data| data.is("ObjectExpression"))?;
        let callee = site
            .call
            .node("callee")
            .filter(|callee| callee.is("MemberExpression"))?;
        let provider = prisma_schema(&site.orm.declaration_file).and_then(|schema| schema.provider);
        let fits = site.orm.orm == Orm::Prisma
            && site.orm.method == "create"
            && argument.nodes("properties").len() == 1
            && provider.is_some_and(|provider| PROVIDERS.contains(&provider.as_str()))
            && is_at_least(site.orm.version.as_deref(), CREATE_MANY_MAJOR, 0)
            && has_no_middleware(site.orm)
            && !extends_client(self.text)
            && self.is_scalar_data(site, data)
            && self.is_row_data(site, data)?;
        fits.then_some((callee.node("property")?, data))
    }

    fn insertion(&mut self, site: &WriteSite<'_, 'v>, part: &str) -> Option<String> {
        let call = (site.call.start(), site.call.end());
        let item = site.found.item.as_str();
        if site.orm.orm == Orm::Typeorm {
            let mapped = self.typeorm_insert(site)?;
            let data = site.call.list("arguments").first().copied().flatten()?;
            return Some(spliced(
                self.text,
                call,
                &[((data.start(), data.end()), format!("{part}{mapped}"))],
            ));
        }
        let (property, data) = self.prisma_insert(site)?;
        let mapped = format!("{part}.map(({item}) => ({}))", self.source(data));
        Some(spliced(
            self.text,
            call,
            &[
                ((property.start(), property.end()), "createMany".to_string()),
                ((data.start(), data.end()), mapped),
            ],
        ))
    }

    /// `insertSuggestion`.
    pub fn insert_suggestion(&mut self, site: &WriteSite<'_, 'v>) -> Option<Batch> {
        const PART: &str = "\u{1}";
        let template = self.insertion(site, PART)?;
        let statement = |part: &str| format!("await {};", template.replace(PART, part));
        let block = self.chunked_loop(
            site,
            Chunking {
                source: self.source(site.found.iterable).to_string(),
                size: INSERT_CHUNK,
                prelude: Vec::new(),
                statement: &statement,
            },
        )?;
        Some(Batch {
            message_id: "batchInsert",
            edits: vec![Edit::replace(site.statement.start(), site.statement.end(), block)],
        })
    }
}
