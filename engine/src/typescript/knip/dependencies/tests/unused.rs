use super::{hand_back, issues, none};
use serde_json::json;

fn manifest(rest: &str) -> String {
    format!("{{\n  \"name\": \"fixture\",\n  \"private\": true,\n  \"main\": \"src/index.ts\",\n{rest}\n}}\n")
}

const INDEX: (&str, &str) = ("src/index.ts", "import 'used';\n");

#[test]
fn a_listed_package_nothing_names_is_unused() {
    let text = manifest(
        "  \"dependencies\": {\n    \"used\": \"1\",\n\
\x20   \"left\": \"1\"\n  },\n  \"devDependencies\": {\n    \"dev\": \"1\"\n  }",
    );
    let files = [("package.json", text.as_str()), INDEX];
    let wanted = ["package.json dependencies left:7:6:110", "package.json devDependencies dev:10:6:154"];
    assert_eq!(issues("unused", &none(), &files), wanted);
    let config = json!({ "ignoreDependencies": ["left", "^de"] });
    assert!(issues("unused-ignored", &config, &files).is_empty());
    let config = json!({ "ignoreDependencies": ["left!"], "rules": { "devDependencies": "off" } });
    assert_eq!(issues("unused-production", &config, &files), wanted[..1]);
    let config = json!({ "rules": { "dependencies": "off" } });
    assert!(issues("unused-off", &config, &files).is_empty());
}

// knip looks for the quoted name from the last line that mentions the section on, whichever section it is in, and
// leaves the place out when there is none.
#[test]
fn a_manifest_on_one_line_has_no_places() {
    let text = r#"{"name":"fixture","private":true,"main":"src/index.ts","dependencies":{"used":"1","left":"1"}}"#;
    assert_eq!(issues("line", &none(), &[("package.json", text), INDEX]), ["package.json dependencies left"]);
}

// A dependency listed twice is always an unused devDependency; knip itself and typescript are only reported then.
#[test]
fn a_dependency_listed_twice_is_reported_in_dev_dependencies() {
    let text = manifest(
        "  \"dependencies\": { \"used\": \"1\", \"typescript\": \"1\" },\n\
\x20 \"devDependencies\": { \"used\": \"1\", \"typescript\": \"1\", \"knip\": \"1\" }",
    );
    let wanted = ["package.json devDependencies typescript", "package.json devDependencies used"];
    assert_eq!(issues("twice", &none(), &[("package.json", &text), INDEX]), wanted);
}

// A script's binary uses the package that installs it; one that no listed package installs is an unlisted binary,
// unless it is a command knip expects on every machine.
#[test]
fn a_binary_that_only_a_script_calls_uses_its_package() {
    let text = manifest(
        "  \"scripts\": { \"build\": \"one build && rm -rf dist\", \"x\": \"nosuch\" },\n\
\x20 \"devDependencies\": { \"tool\": \"1\" }",
    );
    let files = [
        ("package.json", text.as_str()),
        ("src/index.ts", ""),
        ("node_modules/tool/package.json", r#"{"bin":{"one":"a.js"}}"#),
    ];
    assert_eq!(issues("binary", &none(), &files), ["package.json binaries nosuch"]);
    let config = json!({ "ignoreBinaries": ["no.*"] });
    assert!(issues("binary-ignored", &config, &files).is_empty());
}

// `@types/x` is used with `x`, unless `x` brings its own types; those of node, bun and jest always are.
#[test]
fn a_types_package_is_used_with_its_package() {
    let list = "\"used\": \"1\", \"@types/used\": \"1\", \
\"typed\": \"1\", \"@types/typed\": \"1\", \"@types/node\": \"1\", \"@types/ghost\": \"1\"";
    let text = manifest(&format!("  \"devDependencies\": {{ {list} }}"));
    let files = [
        ("package.json", text.as_str()),
        ("src/index.ts", "import 'used';\nimport 'typed';\n"),
        ("node_modules/typed/package.json", r#"{"main":"i.js","types":"i.d.ts"}"#),
        ("node_modules/typed/i.js", ""),
        ("node_modules/typed/i.d.ts", ""),
    ];
    let wanted = ["package.json devDependencies @types/ghost", "package.json devDependencies @types/typed"];
    assert_eq!(issues("typed", &none(), &files), wanted);
}

// A peer of a used package is used, through any number of packages, and two packages that name each other are not.
#[test]
fn peers_of_used_packages_are_used() {
    let text = manifest(
        "  \"dependencies\": { \"used\": \"1\", \"mid\": \"1\", \"far\": \"1\", \"ring\": \"1\", \"gnir\": \"1\" }",
    );
    let files = [
        ("package.json", text.as_str()),
        INDEX,
        ("node_modules/used/package.json", r#"{"main":"i.js","peerDependencies":{"mid":"*"}}"#),
        ("node_modules/used/i.js", ""),
        ("node_modules/mid/package.json", r#"{"peerDependencies":{"far":"*"}}"#),
        ("node_modules/ring/package.json", r#"{"peerDependencies":{"gnir":"*"}}"#),
        ("node_modules/gnir/package.json", r#"{"peerDependencies":{"ring":"*"}}"#),
    ];
    let wanted = ["package.json dependencies gnir", "package.json dependencies ring"];
    assert_eq!(issues("peer-chain", &none(), &files), wanted);
}

#[test]
fn an_optional_peer_that_is_used_is_reported() {
    let text = manifest(
        "  \"peerDependencies\": { \"used\": \"1\", \"other\": \"1\" },\n\
\x20 \"peerDependenciesMeta\": { \"used\": { \"optional\": true } }",
    );
    let files = [("package.json", text.as_str()), ("src/index.ts", "import 'used';\nimport 'other';\n")];
    assert_eq!(issues("optional-peer", &none(), &files), ["package.json optionalPeerDependencies used"]);
}

// The manifest's own `imports` use the packages they map to.
#[test]
fn a_package_the_imports_map_names_is_used() {
    let text = manifest(
        "  \"imports\": { \"#x\": \"mapped/deep\" },\n  \"dependencies\": { \"mapped\": \"1\", \"left\": \"1\" }",
    );
    let files = [("package.json", text.as_str()), ("src/index.ts", "")];
    assert_eq!(issues("imports-map", &none(), &files), ["package.json dependencies left"]);
}

#[test]
fn workspaces_and_published_types_go_back() {
    let source = ("src/index.ts", "");
    let monorepo = r#"{"private":true,"main":"src/index.ts","workspaces":["a"]}"#;
    let reason = hand_back("monorepo", &none(), &[("package.json", monorepo), source]);
    assert_eq!(reason, "a workspace with workspaces");
    let published = ("package.json", r#"{"main":"src/index.ts"}"#);
    let files = [published, source, ("dist/index.d.ts", "import 'ghost';")];
    assert_eq!(
        hand_back("published", &json!({ "project": ["src/**"] }), &files),
        "declaration files of a published package"
    );
    assert!(issues("published-clean", &none(), &files[..2]).is_empty());
}
