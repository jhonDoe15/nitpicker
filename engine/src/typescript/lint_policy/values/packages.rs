//! What the packages in a project's `package.json` say about it.
use crate::typescript::runner::manifest::Manifest;
use serde_json::Value;
use std::path::Path;
use std::sync::{Arc, LazyLock};

pub const REACT: [&str; 1] = ["react"];
pub const I18N: [&str; 2] = ["react-intl", "@formatjs/intl"];
pub const NATIVE: [&str; 2] = ["react-native", "expo"];
pub const NATIVE_TESTING: [&str; 1] = ["@testing-library/react-native"];
pub const NEST: [&str; 1] = ["@nestjs/core"];
pub const BROWSER_APP_TOOLS: [&str; 3] = ["next", "nuxt", "vite"];
pub const ROUTE_HANDLERS: [&str; 4] = ["next", "@sveltejs/kit", "astro", "@solidjs/start"];
pub const SERVERS: [&str; 13] = [
    "@nestjs/core",
    "express",
    "fastify",
    "hono",
    "koa",
    "@hapi/hapi",
    "restify",
    "@adonisjs/core",
    "@feathersjs/feathers",
    "@apollo/server",
    "graphql-yoga",
    "elysia",
    "h3",
];
pub const SQL_LIBRARIES: [&str; 7] = [
    "@prisma/client",
    "drizzle-orm",
    "kysely",
    "postgres",
    "slonik",
    "@databases/pg",
    "sql-template-strings",
];
const ORMS: [(&str, &str); 8] = [
    ("typeorm", "typeorm"),
    ("@prisma/client", "prisma"),
    ("prisma", "prisma"),
    ("drizzle-orm", "drizzle"),
    ("kysely", "kysely"),
    ("knex", "knex"),
    ("sequelize", "sequelize"),
    ("sequelize-typescript", "sequelize"),
];
static BROWSER_FRAMEWORKS: LazyLock<Vec<String>> = LazyLock::new(|| {
    serde_json::from_str(include_str!(
        "../../../../../shared/library-behaviours/browser-frameworks.json"
    ))
    .expect("browser-frameworks.json is valid")
});

pub struct Packages(Option<Arc<Manifest>>);

impl Packages {
    pub fn of(root: &Path) -> Packages {
        Packages(Manifest::read(root))
    }

    fn in_section(&self, section: &str) -> impl Iterator<Item = &str> {
        self.0.iter().flat_map(move |manifest| manifest.names(section))
    }

    fn installed(&self) -> impl Iterator<Item = &str> {
        ["dependencies", "devDependencies"]
            .into_iter()
            .flat_map(|section| self.in_section(section))
    }

    fn is_optional_peer(&self, name: &str) -> bool {
        let json = self.0.as_ref().and_then(|manifest| manifest.json.as_ref());
        let peers = json.and_then(|json| json.get("peerDependenciesMeta"));
        peers.is_some_and(|peers| peers[name]["optional"] == Value::Bool(true))
    }

    pub fn names_any(&self, names: &[&str]) -> bool {
        self.installed().any(|name| names.contains(&name))
    }

    pub fn first_of(&self, names: &[&'static str]) -> Option<&'static str> {
        names
            .iter()
            .copied()
            .find(|wanted| self.installed().any(|name| name == *wanted))
    }

    /// Whether it uses one of the packages, or works with it as a peer or an optional dependency.
    pub fn supports(&self, names: &[&str]) -> bool {
        let peers = self
            .in_section("peerDependencies")
            .filter(|name| !self.is_optional_peer(name));
        self.names_any(names)
            || peers
                .chain(self.in_section("optionalDependencies"))
                .any(|name| names.contains(&name))
    }

    /// Whether production code runs with one of the packages.
    pub fn runs_with(&self, names: &[&str]) -> bool {
        ["dependencies", "peerDependencies"]
            .into_iter()
            .flat_map(|section| self.in_section(section))
            .any(|name| names.contains(&name))
    }

    pub fn names_browser_framework(&self) -> bool {
        self.installed()
            .any(|name| BROWSER_FRAMEWORKS.iter().any(|framework| framework == name))
    }

    pub fn orms(&self) -> Vec<String> {
        let mut orms: Vec<String> = self
            .installed()
            .filter_map(|name| match name.strip_prefix("@mikro-orm/") {
                Some(_) => Some("mikro"),
                None => ORMS.iter().find(|(package, _)| *package == name).map(|(_, orm)| *orm),
            })
            .map(ToString::to_string)
            .collect();
        orms.sort_unstable();
        orms.dedup();
        orms
    }
}

#[cfg(test)]
mod tests {
    use super::Packages;

    #[test]
    fn a_project_has_the_orms_its_packages_name() {
        let root = std::env::temp_dir().join(format!("nitpicker-policy-orms-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let packages = r#"{ "dependencies": { "react": "19.0.0", "prisma": "6.0.0", "@prisma/client": "6.0.0",
            "@mikro-orm/core": "6.0.0", "@mikro-orm/postgresql": "6.0.0" }, "devDependencies": { "knex": "3.0.0" } }"#;
        std::fs::write(root.join("package.json"), packages).unwrap();
        let orms = Packages::of(&root).orms();
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(orms, ["knex", "mikro", "prisma"]);
    }
}
