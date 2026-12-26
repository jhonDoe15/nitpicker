//! Every public class of `java.base` (JDK 21, `tests/jdk-returns/java-base-classes.txt`) has rows in
//! `jdk-returns.tsv`, except the ones in `tests/jdk-returns/unmeasured.txt`: those still wait for a SpotBugs
//! measurement (interfaces with only abstract methods, and the preview APIs of JDK 21, were never measured).
//! A class without rows makes the engine take its calls as having an effect, so it misses what SpotBugs reports.
//! Measure a class, add its rows, and delete it from `unmeasured.txt`; a class listed there that has rows fails too.
use std::collections::BTreeSet;
use std::path::Path;

fn lines(path: &Path) -> BTreeSet<String> {
    std::fs::read_to_string(path)
        .expect("file")
        .lines()
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
}

#[test]
fn every_public_java_base_class_has_rows_or_waits_for_a_measurement() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let measured: BTreeSet<String> = std::fs::read_to_string(root.join("src/java/spotbugs/returns/jdk-returns.tsv"))
        .expect("table")
        .lines()
        .filter_map(|line| line.split('\t').nth(1).map(str::to_string))
        .collect();
    let all = lines(&root.join("tests/jdk-returns/java-base-classes.txt"));
    let waiting = lines(&root.join("tests/jdk-returns/unmeasured.txt"));
    let missing: Vec<&String> = all
        .iter()
        .filter(|class| !measured.contains(*class) && !waiting.contains(*class))
        .collect();
    assert!(
        missing.is_empty(),
        "public java.base classes with no rows; measure them or list them in unmeasured.txt: {missing:?}"
    );
    let stale: Vec<&String> = waiting
        .iter()
        .filter(|class| measured.contains(*class) || !all.contains(*class))
        .collect();
    assert!(
        stale.is_empty(),
        "listed in unmeasured.txt but measured or not a java.base class: {stale:?}"
    );
}
