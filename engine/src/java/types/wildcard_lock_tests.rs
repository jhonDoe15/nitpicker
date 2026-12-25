//! UnsafeWildcard's gate reads the class files once, on the first ask, and every file's checks ask it from the workers
//! of the global pool. A read that ran its parallel loop on those workers could take another file's checks while it
//! waits, and that file would wait for the read that waits for it (#3153).
use super::project::build;
use crate::engine::source::SourceFile;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

const SOURCE: &str = "package p;\nclass Box<T extends Number> { java.util.List<? extends T> items; }\n";
const JARS: usize = 48;
const ROUNDS: usize = 6;
const ASKS: usize = 96;
const THREADS: usize = 8;
const LIMIT: Duration = Duration::from_secs(120);

fn javac(dir: &Path) -> PathBuf {
    let sources = dir.join("src");
    let classes = dir.join("classes");
    std::fs::create_dir_all(sources.join("l")).expect("folder");
    let mut paths = Vec::new();
    for at in 0..JARS {
        let path = sources.join("l").join(format!("L{at}.java"));
        std::fs::write(
            &path,
            format!("package l;\npublic class L{at}<T extends Number> {{ public T get() {{ return null; }} }}\n"),
        )
        .expect("source");
        paths.push(path);
    }
    let javac = Path::new(&std::env::var("JAVA_HOME").expect("JAVA_HOME"))
        .join("bin")
        .join("javac");
    let status = std::process::Command::new(javac)
        .arg("-d")
        .arg(&classes)
        .args(&paths)
        .env_remove("JAVA_TOOL_OPTIONS")
        .status();
    assert!(status.expect("javac runs").success());
    classes
}

/// One jar per class, so the read has one group per jar besides the JDK's.
fn jars(dir: &Path) -> Vec<PathBuf> {
    let classes = javac(dir);
    (0..JARS)
        .map(|at| {
            let jar = dir.join(format!("l{at}.jar"));
            let mut writer = zip::ZipWriter::new(std::fs::File::create(&jar).expect("jar"));
            let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
            writer.start_file(format!("l/L{at}.class"), options).expect("entry");
            writer
                .write_all(&std::fs::read(classes.join("l").join(format!("L{at}.class"))).expect("class"))
                .expect("bytes");
            writer.finish().expect("written");
            jar
        })
        .collect()
}

fn spin(at: usize) {
    let started = Instant::now();
    let length = Duration::from_micros((at % 12) as u64 * 400);
    while started.elapsed() < length {
        std::hint::spin_loop();
    }
}

/// Asks the gate from jobs injected into a pool, as the per-file checks do, on a fresh index each round. The jobs end
/// at different times, so idle workers take parts of the read's loop while the asker waits on them.
#[test]
fn the_class_file_read_ends_while_other_files_wait_for_it() {
    let dir = std::env::temp_dir().join(format!("nitpicker-engine-wildcard-lock-{}", std::process::id()));
    let options = crate::java::settings::Settings {
        classpath: jars(&dir),
        ..Default::default()
    }
    .options();
    let tree = crate::engine::runner::parse_text(SOURCE, &crate::java::Java).expect("parses");
    let names = crate::java::grammar::names::escaped(SOURCE, &tree);
    let file = SourceFile {
        path: "p/Box.java".to_string(),
        text: SOURCE.to_string(),
        tree,
        names,
        lone_returns: Vec::new(),
        above: Default::default(),
        patterns: Default::default(),
    };
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(THREADS)
        .build()
        .expect("pool");
    let mut ended = true;
    for _ in 0..ROUNDS {
        let project = Arc::new(build(std::slice::from_ref(&file), &options));
        assert!(!project.index.source_super_wildcards && !project.index.manifest_paths);
        let (sender, receiver) = std::sync::mpsc::channel();
        for at in 0..ASKS {
            let (project, sender) = (Arc::clone(&project), sender.clone());
            pool.spawn(move || {
                spin(at);
                let index = &project.index;
                let _ = sender.send(if at % 2 == 0 {
                    index.super_wildcards_may_report()
                } else {
                    index.inline_me_names().is_empty() && index.guarded_names().is_empty()
                });
            });
        }
        let deadline = Instant::now() + LIMIT;
        ended = (0..ASKS).all(|_| {
            receiver
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .is_ok()
        });
        if !ended {
            break;
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(ended, "the gate did not answer every ask within {LIMIT:?}");
}
