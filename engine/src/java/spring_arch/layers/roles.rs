//! `Roles.java`: which classes are controllers, services, repositories, data access and web layer. The project can
//! name more role markers in a file of `role=name` lines (`--roles`, ArchRules' `nitpicker.spring.roles`): a class
//! carries such a marker when it is meta-annotated with it or, being another class, assignable to it.
use super::super::{Classes, utf16_order};
use std::collections::HashMap;

const REACTIVE_CLIENT: &str = "org.springframework.web.reactive.function.client.";
const CONTROLLER: &str = "org.springframework.stereotype.Controller";
const ADVICE: &str = "org.springframework.web.bind.annotation.ControllerAdvice";
const SERVICE: &str = "org.springframework.stereotype.Service";
const REPOSITORY: &str = "org.springframework.stereotype.Repository";
const DATA_REPOSITORY: &str = "org.springframework.data.repository.Repository";
const REPOSITORY_DEFINITION: &str = "org.springframework.data.repository.RepositoryDefinition";
const WEB_PACKAGES: &[&str] = &[
    "jakarta.servlet.",
    "javax.servlet.",
    "org.springframework.web.bind.",
    "org.springframework.web.servlet.",
    "org.springframework.web.multipart.",
    "org.springframework.web.context.request.",
    "org.springframework.web.server.",
    "org.springframework.web.reactive.",
    "org.springframework.http.server.",
];
const DATA_ACCESS: &[&str] = &[
    "org.springframework.jdbc.core.JdbcOperations",
    "org.springframework.jdbc.core.namedparam.NamedParameterJdbcOperations",
    "org.springframework.jdbc.core.simple.JdbcClient",
    "org.springframework.jdbc.core.simple.SimpleJdbcInsertOperations",
    "org.springframework.r2dbc.core.DatabaseClient",
    "org.springframework.data.jdbc.core.JdbcAggregateOperations",
    "org.springframework.data.r2dbc.core.R2dbcEntityOperations",
    "org.springframework.data.mongodb.core.MongoOperations",
    "org.springframework.data.mongodb.core.ReactiveMongoOperations",
    "jakarta.persistence.EntityManager",
    "javax.persistence.EntityManager",
    "jakarta.persistence.EntityManagerFactory",
    "javax.persistence.EntityManagerFactory",
    "org.hibernate.Session",
    "javax.sql.DataSource",
];

#[derive(Default)]
pub struct Roles {
    mapped: HashMap<String, Vec<String>>,
}

impl Roles {
    /// Reads the `role=name` lines of the file; a missing file maps nothing, as an empty property does.
    pub fn load(file: Option<&str>) -> Roles {
        let mut mapped: HashMap<String, Vec<String>> = HashMap::new();
        let text = file
            .and_then(|path| std::fs::read_to_string(path).ok())
            .unwrap_or_default();
        for line in text.split('\n').map(|line| line.strip_suffix('\r').unwrap_or(line)) {
            if let Some((role, name)) = line.split_once('=').filter(|(role, _)| !role.is_empty()) {
                mapped.entry(role.to_string()).or_default().push(name.to_string());
            }
        }
        Roles { mapped }
    }

    fn mapped(&self, classes: &Classes, role: &str, name: &str) -> bool {
        self.mapped.get(role).is_some_and(|markers| {
            markers.iter().any(|marker| {
                classes.meta_annotated(name, marker) || (name != marker && classes.assignable(name, marker))
            })
        })
    }

    pub fn is_controller(&self, classes: &Classes, name: &str) -> bool {
        classes.meta_annotated(name, CONTROLLER) || self.mapped(classes, "controller", name)
    }

    /// The controllers of the run, in the order of the report.
    pub fn controllers<'a>(&self, classes: &'a Classes) -> Vec<&'a String> {
        let mut controllers: Vec<&String> = classes
            .main
            .keys()
            .filter(|name| self.is_controller(classes, name))
            .collect();
        controllers.sort_by(|a, b| utf16_order(a, b));
        controllers
    }

    pub fn is_service(&self, classes: &Classes, name: &str) -> bool {
        classes.meta_annotated(name, SERVICE) || self.mapped(classes, "service", name)
    }

    pub fn is_repository(&self, classes: &Classes, name: &str) -> bool {
        classes.meta_annotated(name, REPOSITORY)
            || classes.meta_annotated(name, REPOSITORY_DEFINITION)
            || classes.assignable(name, DATA_REPOSITORY)
            || self.mapped(classes, "repository", name)
    }

    pub fn is_data_access(&self, classes: &Classes, name: &str) -> bool {
        self.is_repository(classes, name) || DATA_ACCESS.iter().any(|kind| classes.assignable(name, kind))
    }

    pub fn is_web_layer(&self, classes: &Classes, name: &str) -> bool {
        self.is_controller(classes, name)
            || classes.meta_annotated(name, ADVICE)
            || (!name.starts_with(REACTIVE_CLIENT) && WEB_PACKAGES.iter().any(|package| name.starts_with(package)))
    }
}
