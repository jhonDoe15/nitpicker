//! Which files of the program are test sources, as the project layout says. The project's description names the files
//! of the repository. One outside them is a test source when its path says so; otherwise its layout is unknown and the
//! caller leaves the file to the plugin rule, as it does every file when there is no description.
use crate::typescript::lint_facts::{Project, project_at};
use regex::Regex;
use std::cell::OnceCell;
use std::sync::{Arc, LazyLock};

static TEST_PATH: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?:^|/)(?:test|tests|__tests__|__mocks__|test-support|e2e|fixtures|__fixtures__)/|\.(?:test|spec)\.[^/]+$",
    )
    .unwrap()
});

/// The project described at `path`, looked up on the first question: most files ask none.
#[derive(Default)]
pub struct TestSources {
    pub path: Option<String>,
    project: OnceCell<Option<Arc<Project>>>,
}

impl TestSources {
    pub fn at(path: &str) -> TestSources {
        TestSources {
            path: Some(path.to_string()),
            project: OnceCell::new(),
        }
    }

    /// `isTestSource`; `None` when the file is outside the listing and its path does not settle it.
    pub fn is_test(&self, file: &str) -> Option<bool> {
        let described = || self.path.as_deref().and_then(|path| project_at(path).ok());
        let project = self.project.get_or_init(described).as_ref()?;
        let relative = project.below_root(file);
        let named_so = TEST_PATH.is_match(&relative);
        if project.lists(file) {
            return Some(named_so || project.layout.is_test_file(&relative));
        }
        named_so.then_some(true)
    }
}

#[cfg(test)]
mod tests {
    use super::TestSources;

    #[test]
    fn answers_from_the_layout_for_a_listed_file_then_from_the_path() {
        let folder = std::env::temp_dir().join(format!("test-sources-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let named = |name: &str| folder.join(name).to_string_lossy().into_owned();
        std::fs::write(named("policy"), r#"{"layout":{"testRoots":["checks"]}}"#).unwrap();
        std::fs::write(named("listing"), "/a/checks/one.ts\n/a/src/two.ts\n").unwrap();
        let limits = r#"{"unit":{"test":1,"hook":1},"integration":{"test":1,"hook":1}}"#;
        let request = format!(
            r#"{{"root":"/a","policy":{:?},"listing":{:?},"setupFiles":[],"timeouts":{{"tiers":{limits},"parts":[]}},"libraries":{{"validation":[],"logger":[]}}}}"#,
            named("policy"),
            named("listing")
        );
        std::fs::write(named("request"), request).unwrap();
        let sources = TestSources::at(&named("request"));
        let answers = ["checks/one.ts", "src/two.ts", "test/other.ts", "checks/other.ts"]
            .map(|file| sources.is_test(&format!("/a/{file}")));
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(answers, [Some(true), Some(false), Some(true), None]);
        assert_eq!(TestSources::default().is_test("/a/test/other.ts"), None);
        assert_eq!(TestSources::at("/no/such/request").is_test("/a/test/other.ts"), None);
    }
}
