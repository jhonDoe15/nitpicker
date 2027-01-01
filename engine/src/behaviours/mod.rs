//! Which versions of a library behave the way a rule says: the table `shared/library-behaviours/behaviours.json`,
//! asked for the version one file uses.
mod cargo;
pub mod npm;
mod range;
#[cfg(test)]
mod range_cases;

use npm::source::Wanted;
pub use npm::source::declares_any_of;
use serde::Deserialize;
use std::collections::HashMap;
use std::path::Path;
use std::sync::LazyLock;

/// A rule that reports because of a behaviour reports only when it `Holds`.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Answer {
    Holds,
    Differs,
    Unknown,
}

#[derive(Deserialize)]
struct Behaviour {
    ecosystem: String,
    library: String,
    versions: String,
}

const TABLE: &str = include_str!("../../../shared/library-behaviours/behaviours.json");

static BEHAVIOURS: LazyLock<HashMap<String, Behaviour>> =
    LazyLock::new(|| serde_json::from_str(TABLE).expect("behaviours.json is valid"));

fn behaviour(id: &str, ecosystem: &str) -> &'static Behaviour {
    let behaviour = BEHAVIOURS
        .get(id)
        .unwrap_or_else(|| panic!("{id} is not in behaviours.json"));
    assert_eq!(behaviour.ecosystem, ecosystem, "{id} is about another ecosystem");
    behaviour
}

/// The answer for the version of the crate that this Rust source file uses.
pub fn for_crate_of(id: &str, source_file: &Path) -> Answer {
    let behaviour = behaviour(id, "cargo");
    cargo::answer(source_file, &behaviour.library, &behaviour.versions)
}

/// The answer for the version of the npm package that this source file uses, for a rule without types.
pub fn for_source(id: &str, source_file: &Path) -> Answer {
    let behaviour = behaviour(id, "npm");
    npm::source::answer(
        source_file,
        &Wanted {
            library: &behaviour.library,
            versions: &behaviour.versions,
            through: None,
        },
    )
}

/// The same for a package that the source file only uses through its dependency `client`.
pub fn for_dependency_of(client: &str, id: &str, source_file: &Path) -> Answer {
    let behaviour = behaviour(id, "npm");
    npm::source::answer(
        source_file,
        &Wanted {
            library: &behaviour.library,
            versions: &behaviour.versions,
            through: Some(client),
        },
    )
}

/// The answer for the npm package installed beside this declaration file.
pub fn beside_declaration(id: &str, declaration_file: &str) -> Answer {
    let behaviour = behaviour(id, "npm");
    range::answer(
        &behaviour.versions,
        npm::package_version(declaration_file, &behaviour.library).as_deref(),
    )
}

/// The answer for the Maven library whose jar has this manifest; a jar of another artifact says nothing. A title
/// such as `Spring Data JPA` names the artifact `spring-data-jpa`.
pub fn by_manifest(id: &str, manifest: &str) -> Answer {
    let behaviour = behaviour(id, "maven");
    let artifact = behaviour.library.rsplit(':').next();
    let field = |name: &str| {
        manifest
            .lines()
            .find_map(|line| line.strip_prefix(name)?.strip_prefix(": "))
    };
    let title = field("Implementation-Title").map(|title| title.to_lowercase().replace(' ', "-"));
    let version = field("Implementation-Version").filter(|_| title.as_deref() == artifact);
    range::answer(&behaviour.versions, version)
}

#[cfg(test)]
mod manifests {
    use super::{Answer, by_manifest};

    const ID: &str = "spring-tx/transactional-on-non-public-methods";

    fn answer(title: &str, version: &str) -> Answer {
        by_manifest(
            ID,
            &format!("Manifest-Version: 1.0\r\n{title}Implementation-Version: {version}\r\n"),
        )
    }

    #[test]
    fn the_jar_of_the_library_answers_and_any_other_does_not() {
        let own = "Implementation-Title: spring-tx\r\n";
        assert_eq!(answer(own, "6.2.1"), Answer::Holds);
        assert_eq!(answer(own, "5.3.31"), Answer::Differs);
        assert_eq!(answer(own, "5.3.31.RELEASE"), Answer::Unknown);
        assert_eq!(answer("Implementation-Title: my-app\r\n", "6.2.1"), Answer::Unknown);
        assert_eq!(answer("", "6.2.1"), Answer::Unknown);
    }

    #[test]
    fn a_title_written_with_spaces_names_the_artifact() {
        let id = "spring-data-jpa/delete-by-id-ignores-missing";
        let manifest = |version| format!("Implementation-Title: Spring Data JPA\nImplementation-Version: {version}\n");
        assert_eq!(by_manifest(id, &manifest("3.0.2")), Answer::Holds);
        assert_eq!(by_manifest(id, &manifest("3.0.1")), Answer::Differs);
    }
}
