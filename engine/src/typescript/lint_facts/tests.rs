use super::{Project, answer, project_at};
use crate::typescript::rules::Listed;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

static PROJECTS: AtomicUsize = AtomicUsize::new(0);

/// A project on disk with its description, gone when the test ends.
pub struct Placed(PathBuf);

impl Drop for Placed {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const LIBRARIES: &str = r#"{"validation":[
    {"id":"zod","phrase":"a zod schema","example":"schema.parse","call":"schema.safeParse"},
    {"id":"yup","phrase":"a yup schema","example":"schema.validate","call":"schema.validateSync"}],
  "logger":[{"id":"pino","shape":"err-field"},{"id":"winston","shape":"caught-value"}]}"#;
const TIMEOUTS: &str = r#"{"tiers":{"unit":{"test":10,"hook":20},"integration":{"test":180,"hook":300}},
  "parts":[{"name":"slow","include":["test/slow/**"],
    "tiers":{"unit":{"test":77,"hook":78},"integration":{"test":79,"hook":80}}}]}"#;

/// A project in the folder `app` with these files, all of them listed.
pub fn project(policy: &str, files: &[(&str, &str)]) -> Placed {
    let number = PROJECTS.fetch_add(1, Ordering::Relaxed);
    let folder = std::env::temp_dir().join(format!("nitpicker-lint-facts-{}-{number}", std::process::id()));
    let placed = Placed(folder.canonicalize().unwrap_or(folder));
    let described = format!(
        r#"{{"root":{root:?},"policy":{policy:?},"listing":{listing:?},"setupFiles":["src/init.ts"],"timeouts":{TIMEOUTS},"libraries":{LIBRARIES}}}"#,
        root = placed.0.join("app"),
        policy = placed.0.join("policy.json"),
        listing = placed.0.join("files.txt"),
    );
    let app = placed.0.join("app").display().to_string();
    let listing: String = files.iter().map(|(name, _)| format!("{app}/{name}\n")).collect();
    let own = [
        ("policy.json", policy),
        ("project.json", &described),
        ("files.txt", &listing),
    ];
    let inside = files.iter().map(|(name, text)| (format!("app/{name}"), *text));
    for (name, text) in own
        .map(|(name, text)| (name.to_string(), text))
        .into_iter()
        .chain(inside)
    {
        let file = placed.0.join(name);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
    placed
}

impl Placed {
    pub fn read(&self) -> Arc<Project> {
        project_at(&self.0.join("project.json").to_string_lossy()).unwrap()
    }

    fn told(&self, rule: &str, options: &str, file: &str) -> Result<Vec<String>, String> {
        let project = format!("project={}", self.0.join("project.json").display());
        let mut files = [Listed {
            path: String::new(),
            display: file.to_string(),
            settings: vec![project.into(), format!("facts:{rule}={options}").into()],
        }];
        answer(&mut files)?;
        let prefix = format!("{rule}.");
        let settings = files[0].settings.iter().skip(1);
        Ok(settings.map(|setting| setting.replacen(&prefix, "", 1)).collect())
    }

    fn facts(&self, rule: &str, options: &str, file: &str) -> Vec<String> {
        self.told(rule, options, file).unwrap()
    }
}

#[test]
fn a_folder_of_one_casing_decides_unless_the_casing_is_pinned() {
    let names = ["oneName.ts", "twoName.ts", "threeName.ts", "some-name.ts"].map(|name| format!("src/{name}"));
    let mut files: Vec<(&str, &str)> = names.iter().map(|name| (name.as_str(), "")).collect();
    let casing = |project: &Placed, options: &str, file: &str| project.facts("file-name-casing", options, file);
    let most = project("{}", &files);
    let snake = r#"[{"casing":"snake_case"}]"#;
    assert_eq!(
        casing(&most, snake, "src/some-name.ts"),
        ["casing=camelCase", "folder=true", "generated=false"]
    );
    let own = ["casing=snake_case", "folder=false", "generated=false"];
    assert_eq!(
        casing(&most, r#"[{"casing":"snake_case","pinned":true}]"#, "src/some-name.ts"),
        own
    );
    let few = project("{}", &files[..3]);
    assert_eq!(
        casing(&few, snake, "src/oneName.ts"),
        own,
        "two others are too few votes"
    );
    assert_eq!(casing(&most, snake, "../outside/DEMO.ts"), own);
    files.extend([("src/a-b.ts", ""), ("src/c-d.ts", ""), ("src/useCase.ts", "")]);
    let tied = project(r#"{"generatedFiles":["src/new.ts"]}"#, &files);
    assert_eq!(
        casing(&tied, "[]", "src/new.ts"),
        ["casing=kebab-case", "folder=false", "generated=true"]
    );
}

const DEVELOPMENT: &str = "no-dev-dependency-in-production";

#[test]
fn a_package_names_what_it_has_for_development_only() {
    let manifest =
        r#"{"main":"index.js","dependencies":{"react":"1","both":"1"},"devDependencies":{"vitest":"1","both":"1"}}"#;
    let listed = project(
        "{}",
        &[("package.json", manifest), ("src/package.json", r#"{"type":"module"}"#)],
    );
    let facts = listed.facts(DEVELOPMENT, "[]", "src/a.ts");
    assert_eq!(facts[0], r#"dev-only=["vitest"]"#);
    assert!(facts[1].starts_with(
        "hint=If this is intended, add {\"rule\":\"nitpicker/no-dev-dependency-in-production\",\"paths\":[\"src/a.ts\"]"
    ));
    assert!(listed.facts(DEVELOPMENT, "[]", "src/a.stories.tsx").is_empty());
    let unpublished = r#"{"files":["dist"],"devDependencies":{"vitest":"1"}}"#;
    let unpublished = project("{}", &[("package.json", unpublished)]);
    assert!(unpublished.facts(DEVELOPMENT, "[]", "scripts/seed.ts").is_empty());
    assert_eq!(unpublished.facts(DEVELOPMENT, "[]", "src/a.ts").len(), 2);
}

#[test]
fn a_broken_manifest_is_named_and_a_bundled_app_is_not_asked() {
    let broken = project("{}", &[("package.json", "[1]")]);
    assert_eq!(broken.facts(DEVELOPMENT, "[]", "src/a.ts"), ["unreadable=package.json"]);
    let bundled = [
        ("package.json", r#"{"devDependencies":{"vite":"1"}}"#),
        ("vite.config.ts", ""),
    ];
    assert!(project("{}", &bundled).facts(DEVELOPMENT, "[]", "src/a.ts").is_empty());
}

#[test]
fn a_composition_root_is_known_by_its_name_or_the_projects_pattern() {
    let project = project("{}", &[]);
    let root = |options: &str, file: &str| project.facts("no-branch-in-composition-root", options, file);
    assert_eq!(root("[]", "src/main.ts"), ["composition-root=true"]);
    assert_eq!(root("[]", "src/a.ts"), ["composition-root=false"]);
    assert_eq!(
        root(r#"[{"compositionRootPattern":"^.*/src/a\\.ts$"}]"#, "src/a.ts"),
        ["composition-root=true"]
    );
    let console = |options: &str| project.facts("no-production-console", options, "src/a.ts");
    assert_eq!(console("[]"), ["streams-allowed=false"]);
    assert_eq!(console(r#"[{"allowStandardStreams":true}]"#), ["streams-allowed=true"]);
    let broken = project.told(
        "no-branch-in-composition-root",
        r#"[{"compositionRootPattern":"("}]"#,
        "src/a.ts",
    );
    assert!(
        broken
            .unwrap_err()
            .contains("compositionRootPattern: \"(\" is not a regular expression")
    );
}

#[test]
fn services_may_be_looked_up_in_the_entry_files_of_both_languages() {
    let project = project("{}", &[]);
    let python = include_str!("../../../../languages/python/rules/environment/roots.py");
    let stems = python
        .split_once("ENTRY_STEMS = {")
        .and_then(|(_, rest)| rest.split_once('}'))
        .unwrap()
        .0;
    let locator = |file: &str| project.facts("no-service-locator", "[]", file);
    for stem in stems.split('"').skip(1).step_by(2).filter(|stem| *stem != "__main__") {
        assert_eq!(locator(&format!("src/{stem}.ts")), ["root-file=true"], "{stem}");
    }
    assert_eq!(locator("src/orders/domain/app.ts"), ["root-file=false"]);
    assert_eq!(locator("src/orders.ts"), ["root-file=false"]);
}

#[test]
fn tests_and_their_setup_may_write_the_environment() {
    let project = project("{}", &[]);
    let setup = |file: &str| project.facts("no-process-access-outside-composition-root", "[]", file)[1].clone();
    for file in ["src/setupTests.ts", "src/init.ts", "src/unit.test.ts"] {
        assert_eq!(setup(file), "test-setup=true", "{file}");
    }
    assert_eq!(setup("src/a.ts"), "test-setup=false");
}

#[test]
fn the_layout_tells_the_tests_and_their_fixtures() {
    let project = project("{}", &[]);
    let fact = |rule: &str, file: &str| project.facts(rule, "[]", file).join(" ");
    let container = "bounded-container-teardown";
    assert_eq!(fact(container, "test/fixtures/container-teardown.ts"), "fixture=true");
    assert_eq!(fact(container, "test/fixtures/other.ts"), "fixture=false");
    assert_eq!(
        fact("no-interval-polling-in-tests", "test/fixtures/other.ts"),
        "fixture=true"
    );
    assert_eq!(fact("no-uncollected-tests", "test/a.test.ts"), "collected=true");
    assert_eq!(fact("no-uncollected-tests", "test/helpers/a.ts"), "collected=false");
    assert_eq!(fact("no-unused-dom-environment", "test/a.test.ts"), "runnable=true");
    assert_eq!(fact("no-unused-dom-environment", "src/a.ts"), "runnable=false");
    let harness = "integration-test-uses-approved-harness";
    assert_eq!(fact(harness, "test/integration/a.test.ts"), "integration=true");
    assert_eq!(fact(harness, "src/a.test.ts"), "integration=false");
    let production = "test-must-use-production-runtime";
    assert_eq!(fact(production, "test/a.test.ts"), "exempt=false");
    for file in [
        "test/helper.ts",
        "test/contract/a.test.ts",
        "test/a.policy.test.ts",
        "e2e/a.test.ts",
    ] {
        assert_eq!(fact(production, file), "exempt=true", "{file}");
    }
    assert_eq!(
        fact("no-placeholder-implementation", "src/orders.ts"),
        "production=true"
    );
    assert_eq!(
        fact("no-placeholder-implementation", "src/seeds/orders.ts"),
        "production=false"
    );
    assert_eq!(fact("no-test-helpers-in-source", "src/a.ts"), "path=src/a.ts");
}

#[test]
fn a_package_that_is_tests_as_a_whole_has_one_folder_of_integration_tests() {
    let package = project(r#"{"layout":{"sourceRoots":["."],"testRoots":["."]}}"#, &[]);
    let fact = |rule: &str, file: &str| package.facts(rule, "[]", file).join(" ");
    let harness = "integration-test-uses-approved-harness";
    assert_eq!(fact(harness, "integration/a.test.ts"), "integration=true");
    assert_eq!(fact(harness, "unit/integration/a.test.ts"), "integration=false");
    assert_eq!(
        fact("test-must-use-production-runtime", "unit/a.test.ts"),
        "exempt=true"
    );
}

#[test]
fn a_feature_is_named_in_its_contract_only() {
    let project = project(r#"{"layout":{"sourceRoots":["app"]}}"#, &[]);
    let feature = |file: &str| project.facts("contract-infrastructure-type", "[]", file);
    assert_eq!(feature("app/main/features/orders/index.ts"), ["feature=orders"]);
    assert_eq!(feature("app/main/features/orders/service.ts"), ["feature="]);
    assert_eq!(feature("lib/main/features/orders/index.ts"), ["feature="]);
}

#[test]
fn a_test_has_the_time_of_its_kind_and_part() {
    let project = project("{}", &[]);
    let ceilings = |file: &str| project.facts("no-raised-test-timeout", "[]", file).join(" ");
    assert_eq!(ceilings("test/a.test.ts"), "test-ceiling=10 hook-ceiling=20");
    assert_eq!(ceilings("test/a.e2e.test.ts"), "test-ceiling=180 hook-ceiling=300");
    assert_eq!(ceilings("test/slow/a.test.ts"), "test-ceiling=77 hook-ceiling=78");
    assert_eq!(
        project.facts("require-test-process-timeout", "[]", "e2e/a.test.ts"),
        ["timeout=10"]
    );
}

#[test]
fn a_file_has_the_libraries_of_its_package() {
    let policy = r#"{"libraries":{"validation":[],"logger":["pino"],"packages":{
        ".":{"production":{"validation":["zod"],"logger":["pino"]},"development":{"validation":[],"logger":[]}},
        "apps/web":{"production":{"validation":[],"logger":[]},"development":{"validation":["yup","effect"],"logger":["winston"]}}}}}"#;
    let packages = project(policy, &[]);
    let phrase = |file: &str| packages.facts("no-unknown-in-domain", "[]", file).join("");
    assert_eq!(phrase("src/a.ts"), "phrase=a zod schema");
    let loggers = |file: &str| packages.facts("no-dropped-log-arguments", "[]", file).join("");
    assert_eq!(loggers("apps/web/src/a.ts"), r#"loggers=["pino","winston"]"#);
    assert_eq!(loggers("../outside.ts"), r#"loggers=["pino"]"#);
    let effect = |file: &str| packages.facts("effect-prefer-match", "[]", file).join("");
    assert_eq!(
        (effect("src/a.ts").as_str(), effect("apps/web/a.ts").as_str()),
        ("effect=false", "effect=true")
    );
    let shapes = |project: &Placed| {
        project
            .facts("structured-catch-logging", "[]", "apps/web/a.ts")
            .join("")
    };
    assert_eq!(shapes(&packages), "logger-shapes=err-field,caught-value");
    assert_eq!(shapes(&project("{}", &[])), "logger-shapes=err-field");
    let guard = project("{}", &[]).facts("no-handwritten-boundary-guard", "[]", "src/a.ts");
    assert_eq!(
        guard[..3],
        ["phrase=a zod schema", "example=schema.parse", "call=schema.safeParse"]
    );
    assert!(guard[3].starts_with(r#"libraries=[{"#) && !guard[3].contains("yup"));
}

fn strategy(files: &[(&str, &str)]) -> String {
    project("{}", files)
        .facts("no-multiple-collection-joins", "[]", "src/a.ts")
        .join("")
}

#[test]
fn the_configuration_of_the_orm_says_how_it_loads() {
    let manifest = ("package.json", r#"{"dependencies":{"@mikro-orm/core":"^6.0.0"}}"#);
    for (config, expected) in [
        ("export default { loadStrategy: 'joined' };", "joined"),
        ("export default { \"loadStrategy\": LoadStrategy.JOINED, };", "joined"),
        ("export default { loadStrategy: 'select-in' };", "not-joined"),
        ("export default { loadStrategy: process.env.STRATEGY };", "not-joined"),
        (
            "export default { loadStrategy: fast ? 'joined' : 'select-in' };",
            "not-joined",
        ),
        ("export default { loadStrategy };", "not-joined"),
        (
            "export default { entities: ['dist/*.js'], loadStrategy: 'select-in', src: ['a/**/*.ts'] };",
            "not-joined",
        ),
        ("export default { loadStrategy: 'joined' as const };", "joined"),
        ("config.loadStrategy = LoadStrategy.JOINED;", "joined"),
        (
            "export default { debug: true,//loadStrategy: 'joined',\n};",
            "version-default",
        ),
        ("/* loadStrategy: 'joined' */ export default {};", "version-default"),
        (
            "export default { url: 'postgres://db', loadStrategy: 'joined' };",
            "joined",
        ),
    ] {
        let files = [manifest, ("src/mikro-orm.config.ts", config)];
        assert_eq!(strategy(&files), format!("load-strategy={expected}"), "{config}");
    }
    let disagreeing = [
        manifest,
        ("mikro-orm.config.ts", "export default { loadStrategy: 'joined' };"),
        (
            "src/mikro-orm.config.ts",
            "export default { loadStrategy: 'select-in' };",
        ),
    ];
    assert_eq!(strategy(&disagreeing), "load-strategy=not-joined");
    assert_eq!(strategy(&[]), "load-strategy=version-default");
}

#[test]
fn the_driver_of_the_nearest_package_decides_first() {
    const MONGO: &str = r#"{"dependencies":{"@mikro-orm/mongodb":"^6.0.0"}}"#;
    const SQL: &str = r#"{"devDependencies":{"@mikro-orm/sqlite":"^6.0.0"}}"#;
    const BOTH: &str = r#"{"dependencies":{"@mikro-orm/mongodb":"^6.0.0","@mikro-orm/postgresql":"^6.0.0"}}"#;
    let joined = ("mikro-orm.config.ts", "export default { loadStrategy: 'joined' };");
    for (files, expected) in [
        (vec![("package.json", MONGO), joined], "never-joined"),
        (
            vec![("package.json", MONGO), ("src/package.json", r#"{"dependencies":{}}"#)],
            "never-joined",
        ),
        (vec![("package.json", MONGO), ("src/package.json", "{")], "never-joined"),
        (
            vec![("package.json", MONGO), ("src/package.json", SQL)],
            "version-default",
        ),
        (vec![("package.json", BOTH)], "not-joined"),
        (vec![("package.json", BOTH), joined], "joined"),
    ] {
        assert_eq!(strategy(&files), format!("load-strategy={expected}"), "{files:?}");
    }
}

#[test]
fn a_rule_the_engine_has_no_facts_for_is_an_error() {
    let problem = project("{}", &[]).told("no-such-rule", "[]", "src/a.ts").unwrap_err();
    assert!(problem.contains("it knows no facts for no-such-rule"));
}
