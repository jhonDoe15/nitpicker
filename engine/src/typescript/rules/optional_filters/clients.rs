//! `orm-clients.mts`: whether the client a query runs on drops a condition whose value is `undefined`.
use super::sites::{Client, Site};
use crate::behaviours::npm::package_version;
use crate::typescript::rules::contracts::infrastructure::package_of;
use crate::typescript::rules::contracts::prisma::{has_strict_undefined, schemas_for};
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::io_loops::batch::orm::project_files::is_at_least;
use crate::typescript::rules::program_index::nodes::member_name;
use crate::typescript::rules::typed::types::{Types, is_declaration_file};
use crate::typescript::types::nodes::parse_handle;
use crate::typescript::types::tables::{kind as k, type_flags};

const PRISMA_CLIENT: &str = "@prisma/client";
const TYPEORM: &str = "typeorm";
const RAW_QUERY: &str = "$queryRaw";
const WHERE_SETTING: &str = "invalidWhereValuesBehavior";

/// Whether a source file of the program sets what TypeORM does with a missing value, read once for the run.
#[derive(Default)]
struct Setting(Option<bool>);

fn handles_invalid_values(types: &mut Types) -> bool {
    let Setting(known) = types.take_store();
    let found = known.unwrap_or_else(|| {
        types.program_files().iter().any(|file| {
            let own = !is_declaration_file(file) && !file.contains("/node_modules/");
            own && crate::engine::encoding::read_typescript(file).is_ok_and(|text| text.contains(WHERE_SETTING))
        })
    });
    types.put_store(Setting(Some(found)));
    found
}

fn drops_in_typeorm(types: &mut Types, file: &str) -> bool {
    let version = package_version(file, TYPEORM);
    let mongo = file.rsplit('/').next().is_some_and(|name| name.starts_with("Mongo"));
    version.is_some() && !is_at_least(version.as_deref(), 1, 0) && !mongo && !handles_invalid_values(types)
}

fn drops_in_prisma(types: &mut Types, model: &At, client: &At, file: Option<&str>) -> bool {
    let Some(kind) = types.type_at_handle(&client.handle()) else {
        return false;
    };
    let unresolved = kind.flags & type_flags::ANY != 0;
    let generated = file.and_then(package_of).as_deref() == Some(PRISMA_CLIENT);
    let delegate = member_name(model).is_some_and(|name| name.starts_with(|first: char| first.is_ascii_lowercase()));
    if !((unresolved && delegate) || generated || types.property(&kind, RAW_QUERY).is_some()) {
        return false;
    }
    let schemas = schemas_for(types.file(), file);
    !(unresolved && schemas.is_empty()) && !schemas.iter().any(|schema| has_strict_undefined(schema))
}

fn declaration_file(types: &mut Types, name: &At) -> Option<String> {
    let found = types.session.symbol_at(&name.handle());
    let symbol = types.answered(found.map(Some)).flatten()?;
    let (_, _, path) = parse_handle(symbol.declarations.first()?)?;
    Some(path.to_string())
}

/// `droppingClient`.
pub fn dropping_client(types: &mut Types, site: &Site) -> Option<Client> {
    let file = site
        .callee
        .child("name")
        .and_then(|name| declaration_file(types, &name));
    if let Some(file) = file
        .as_deref()
        .filter(|file| package_of(file).as_deref() == Some(TYPEORM))
    {
        return (site.clients.contains(&Client::Typeorm) && drops_in_typeorm(types, file)).then_some(Client::Typeorm);
    }
    let model = site
        .callee
        .child("expression")
        .filter(|model| model.is(k::PROPERTY_ACCESS_EXPRESSION))?;
    let client = model
        .child("expression")
        .filter(|_| site.clients.contains(&Client::Prisma))?;
    drops_in_prisma(types, &model, &client, file.as_deref()).then_some(Client::Prisma)
}
