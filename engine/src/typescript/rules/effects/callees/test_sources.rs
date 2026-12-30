//! Which files of the program are test sources, as the project layout says. The JavaScript side writes a
//! file once per run and package: the package folder on the first line, then `1` or `0` and an absolute path for every
//! file of the listing. A file outside the listing is a test source when its path says so; otherwise its
//! layout is unknown and the caller leaves the file to the plugin rule, as it does every file when the listing
//! is missing.
use regex::Regex;
use rustc_hash::FxHashMap;
use std::cell::OnceCell;
use std::sync::LazyLock;

static TEST_PATH: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?:^|/)(?:test|tests|__tests__|__mocks__|test-support|e2e|fixtures|__fixtures__)/|\.(?:test|spec)\.[^/]+$",
    )
    .unwrap()
});

/// The listing at `path`, read on the first question: most files ask none.
#[derive(Default)]
pub struct TestSources {
    pub path: Option<String>,
    listing: OnceCell<Option<Listing>>,
}

struct Listing {
    directory: String,
    verdicts: FxHashMap<String, bool>,
}

/// `path.relative` for absolute POSIX paths.
fn relative(from: &str, to: &str) -> String {
    let from: Vec<&str> = from.split('/').filter(|part| !part.is_empty()).collect();
    let to: Vec<&str> = to.split('/').filter(|part| !part.is_empty()).collect();
    let common = from.iter().zip(&to).take_while(|(left, right)| left == right).count();
    let up = std::iter::repeat_n("..", from.len() - common);
    up.chain(to[common..].iter().copied()).collect::<Vec<_>>().join("/")
}

impl Listing {
    fn read(path: &str) -> Option<Listing> {
        let text = crate::engine::encoding::read_typescript(path).ok()?;
        let mut lines = text.lines();
        let directory = lines.next()?.trim_end_matches('/');
        let directory = if directory.is_empty() { "/" } else { directory }.to_string();
        let verdicts = lines
            .filter_map(|line| line.split_once('\t'))
            .map(|(verdict, file)| (file.to_string(), verdict == "1"))
            .collect();
        Some(Listing { directory, verdicts })
    }
}

impl TestSources {
    pub fn at(path: &str) -> TestSources {
        TestSources {
            path: Some(path.to_string()),
            listing: OnceCell::new(),
        }
    }

    /// `isTestSource`; `None` when the file is outside the listing and its path does not settle it.
    pub fn is_test(&self, file: &str) -> Option<bool> {
        let listing = self
            .listing
            .get_or_init(|| self.path.as_deref().and_then(Listing::read))
            .as_ref()?;
        if let Some(known) = listing.verdicts.get(file) {
            return Some(*known);
        }
        let matched = TEST_PATH.is_match(&relative(&listing.directory, file));
        matched.then_some(true)
    }
}

#[cfg(test)]
mod tests {
    use super::{TestSources, relative};

    #[test]
    fn answers_from_the_listing_then_from_the_path() {
        let file = std::env::temp_dir().join(format!("test-sources-{}", std::process::id()));
        let sources = TestSources::at(&file.to_string_lossy());
        std::fs::write(&file, "/a/\n1\t/a/spec.ts\n0\t/a/test/kept.ts\n").unwrap();
        assert_eq!(sources.is_test("/a/spec.ts"), Some(true));
        std::fs::remove_file(&file).unwrap();
        assert_eq!(sources.is_test("/a/test/kept.ts"), Some(false));
        assert_eq!(sources.is_test("/a/test/other.ts"), Some(true));
        assert_eq!(sources.is_test("/a/other.ts"), None);
        assert_eq!(TestSources::default().is_test("/a/test/other.ts"), None);
        assert_eq!(
            TestSources::at(&file.to_string_lossy()).is_test("/a/test/other.ts"),
            None
        );
    }

    #[test]
    fn relative_paths_climb_out_of_the_directory() {
        assert_eq!(relative("/a/b", "/a/b/c/d.ts"), "c/d.ts");
        assert_eq!(relative("/a/b", "/a/x/d.ts"), "../x/d.ts");
        assert_eq!(relative("/", "/a/d.ts"), "a/d.ts");
    }
}
