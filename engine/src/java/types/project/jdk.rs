//! Where the run's JDK is and its version.
use std::path::PathBuf;

pub(super) fn jdk_home() -> PathBuf {
    PathBuf::from(
        crate::engine::settings::text("--jdk")
            .map(String::from)
            .or_else(|| std::env::var("JAVA_HOME").ok())
            .unwrap_or_default(),
    )
}

/// The major version of the JDK, from its `release` file; zero when it is unknown.
pub fn jdk_major() -> u32 {
    static MAJOR: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *MAJOR.get_or_init(read_jdk_major)
}

fn read_jdk_major() -> u32 {
    let text = std::fs::read_to_string(jdk_home().join("release")).unwrap_or_default();
    let version = text
        .lines()
        .find_map(|line| line.strip_prefix("JAVA_VERSION="))
        .unwrap_or_default()
        .trim_matches('"');
    let first = version.split(['.', '-', '+']).next().unwrap_or_default();
    let major = if first == "1" {
        version.split('.').nth(1).unwrap_or_default()
    } else {
        first
    };
    major.parse().unwrap_or(0)
}
