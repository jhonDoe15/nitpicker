use super::code::{Module, Modules};
use super::elsewhere::{FRAMEWORKS, Middleware, hosted, mocks, read_config, read_middleware, serves};
use super::report::{App, Others};
use super::routes::{Disk, Package, endpoints};
use crate::stated::settings::is_test_or_story;
use crate::typescript::EXTENSIONS;
use crate::typescript::support::each_file::has_extension;
use std::collections::HashSet;
use std::rc::Rc;

const SIGNS: [&str; 11] = [
    "express",
    "fastify",
    "koa",
    "hono",
    "@nestjs/core",
    "createServer",
    "createSecureServer",
    "elysia",
    "h3",
    "Bun.serve",
    "Deno.serve",
];
const FUNCTIONS: [&str; 2] = ["netlify/functions/", "netlify/edge-functions/"];
const MAX_SCRIPT: u64 = 256 * 1024;
const MAX_REACHED: usize = 4000;

pub fn reached(modules: &Modules, own: &Files) -> Vec<Rc<Module>> {
    let mut queue: Vec<Rc<Module>> = own.iter().map(|(_, module)| module.clone()).collect();
    let mut seen: HashSet<_> = queue.iter().map(|module| module.path.clone()).collect();
    let mut at = 0;
    while at < queue.len() && queue.len() < MAX_REACHED {
        let module = queue[at].clone();
        at += 1;
        for found in module
            .imports
            .iter()
            .filter_map(|source| modules.followed(source, &module))
        {
            if seen.insert(found.path.clone()) {
                queue.push(found);
            }
        }
    }
    queue
}

pub struct Found {
    pub routes: App,
    pub can_be_judged: bool,
}

pub struct Repository {
    disk: Disk,
    pub apps: Vec<Found>,
    servers: Vec<String>,
}

type Files = [(String, Rc<Module>)];

fn unlisted_servers<'d>(modules: &Modules, disk: &'d Disk, files: &Files) -> Vec<&'d str> {
    let listed: HashSet<String> = files
        .iter()
        .map(|(name, _)| format!("{}{name}", disk.project))
        .collect();
    let is_candidate =
        |file: &&String| has_extension(file, EXTENSIONS) && !is_test_or_story(file) && !listed.contains(*file);
    let may_serve = |file: &str| {
        let path = disk.root.join(file);
        let is_small = path.metadata().is_ok_and(|found| found.len() < MAX_SCRIPT);
        let text = is_small
            .then(|| std::fs::read_to_string(&path).ok())
            .flatten()
            .unwrap_or_default();
        SIGNS.iter().any(|sign| text.contains(sign)) && modules.load(&path).is_some_and(|module| serves(&module))
    };
    disk.files
        .iter()
        .filter(is_candidate)
        .map(String::as_str)
        .filter(|file| may_serve(file))
        .collect()
}

fn serving(modules: &Modules, disk: &Disk, files: &Files) -> Vec<String> {
    let depends = |package: &&Package| FRAMEWORKS.iter().any(|name| package.depends(name, &["dependencies"]));
    let mut found: Vec<String> = disk
        .packages
        .iter()
        .filter(depends)
        .map(|package| package.folder.clone())
        .collect();
    let with_code = files.iter().filter(|(_, module)| serves(module));
    let named = with_code.map(|(name, _)| format!("{}{name}", disk.project));
    let named = named.chain(unlisted_servers(modules, disk, files).into_iter().map(String::from));
    found.extend(
        named
            .filter_map(|name| disk.package_of(&name))
            .map(|package| package.folder.clone()),
    );
    let is_function = |file: &String| FUNCTIONS.iter().any(|folder| file.contains(folder));
    found.extend(disk.files.iter().any(is_function).then(|| "netlify/".to_string()));
    found
}

fn middleware(modules: &Modules, disk: &Disk, folder: &str) -> Vec<Middleware> {
    let places = ["", "src/"]
        .iter()
        .flat_map(|source| ["middleware", "proxy"].map(|stem| (source, stem)));
    let found = places.filter_map(|(source, stem)| disk.config_of(&format!("{folder}{source}"), stem));
    found
        .map(|file| read_middleware(modules, &disk.root.join(file)))
        .collect()
}

fn app(modules: &Modules, disk: &Disk, folder: &str) -> App {
    let config = disk.config_of(folder, "next.config").map(|file| disk.root.join(file));
    let config = read_config(modules, config.as_deref());
    let endpoints = endpoints(modules, disk, folder, &config.page_extensions);
    let project = disk.project.clone();
    App {
        folder: folder.to_string(),
        project,
        config,
        endpoints,
        middleware: Vec::new(),
        hosted: Vec::new(),
    }
}

impl Repository {
    pub fn files_of(&self, folder: &str, files: &Files) -> Vec<(String, Rc<Module>)> {
        let is_own = |name: &str| {
            let name = format!("{}{name}", self.disk.project);
            self.disk
                .package_of(&name)
                .is_some_and(|package| package.folder == folder)
        };
        files.iter().filter(|(name, _)| is_own(name)).cloned().collect()
    }

    pub fn others(&self, at: usize) -> Others<'_> {
        let own = &self.apps[at].routes.folder;
        let apps = self
            .apps
            .iter()
            .enumerate()
            .filter(|(other, _)| *other != at)
            .map(|(_, app)| &app.routes);
        Others {
            apps: apps.collect(),
            has_server: self.servers.iter().any(|folder| folder != own),
        }
    }
}

pub fn read(modules: &Modules, disk: Disk, files: &Files) -> Repository {
    let servers = serving(modules, &disk, files);
    let folders: Vec<String> = disk
        .packages
        .iter()
        .filter(|package| disk.is_app(package))
        .map(|package| package.folder.clone())
        .collect();
    let mut repository = Repository {
        disk,
        apps: Vec::new(),
        servers,
    };
    for folder in folders {
        let mut routes = app(modules, &repository.disk, &folder);
        let own = repository.files_of(&folder, files);
        let is_mocked = reached(modules, &own).iter().any(mocks);
        let is_answered_elsewhere = routes.config.is_silent || repository.servers.contains(&folder) || is_mocked;
        let settings = [repository.disk.root.clone(), repository.disk.root.join(&folder)];
        let settings: Option<Vec<_>> = settings.iter().map(|at| hosted(at)).collect();
        let can_be_judged = settings.is_some() && !is_answered_elsewhere;
        routes.middleware = middleware(modules, &repository.disk, &folder);
        routes.hosted = settings.into_iter().flatten().flatten().collect();
        repository.apps.push(Found { routes, can_be_judged });
    }
    repository
}
