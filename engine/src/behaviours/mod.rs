//! Which versions of a library behave the way a rule says: the table `shared/library-behaviours/behaviours.json`,
//! asked for the version one file uses.
pub mod npm;
mod range;
#[cfg(test)]
mod range_cases;

use serde::Deserialize;
use std::collections::HashMap;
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

static BEHAVIOURS: LazyLock<HashMap<String, Behaviour>> =
    LazyLock::new(|| serde_json::from_str(include_str!("../../../shared/library-behaviours/behaviours.json")).expect("behaviours.json is valid"));

fn npm_package(id: &str) -> &'static Behaviour {
    let behaviour = BEHAVIOURS.get(id).unwrap_or_else(|| panic!("{id} is not in behaviours.json"));
    assert_eq!(behaviour.ecosystem, "npm", "{id} is not about an npm package");
    behaviour
}

/// The answer for the npm package installed beside this declaration file.
pub fn beside_declaration(id: &str, declaration_file: &str) -> Answer {
    let behaviour = npm_package(id);
    range::answer(&behaviour.versions, npm::package_version(declaration_file, &behaviour.library).as_deref())
}

/// The answer for the npm package installed for this file of the project, for a rule without types.
pub fn installed_for(id: &str, file: &std::path::Path) -> Answer {
    let behaviour = npm_package(id);
    range::answer(&behaviour.versions, npm::installed_version(file, &behaviour.library).as_deref())
}
