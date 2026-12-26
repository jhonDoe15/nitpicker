//! `ValidationProviderMissing` (#5012) over `fixtures/validationprovider`, with class folders in place of jars.
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

const BOOT: &str = "org/springframework/boot/SpringApplication.class";
const SPRING_6: &str = "org/springframework/aot/AotDetector.class";
const JAKARTA: &str = "META-INF/services/jakarta.validation.spi.ValidationProvider";
const JAVAX: &str = "META-INF/services/javax.validation.spi.ValidationProvider";
const ASKING: [&str; 3] = ["Application.java", "OrderController.java", "OrderRequest.java"];
static RUNS: AtomicUsize = AtomicUsize::new(0);

fn folder() -> PathBuf {
    let run = RUNS.fetch_add(1, Ordering::Relaxed);
    let folder = std::env::temp_dir().join(format!("nitpicker-engine-provider-{}-{run}", std::process::id()));
    fs::create_dir_all(&folder).expect("folder");
    folder
}

fn holding(folder: &Path, entry: &str, names: &[&str]) -> PathBuf {
    let entry = folder.join(entry);
    for name in names {
        let file = entry.join(name);
        fs::create_dir_all(file.parent().expect("parent")).expect("folder");
        fs::write(file, "").expect("file");
    }
    entry
}

/// The messages, each with its file and line, for a class path of `entries`; `None`: no class path is given.
fn found(files: &[&str], entries: Option<Vec<PathBuf>>, folder: &Path) -> Vec<String> {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/validationprovider");
    let out = folder.join("out.json");
    let mut command = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    command
        .args(["--rules", "ValidationProviderMissing", "--out"])
        .arg(&out)
        .args(files.iter().map(|file| fixtures.join(file)));
    if let Some(entries) = entries {
        command
            .arg("--main-classpath")
            .arg(std::env::join_paths(entries).expect("paths"));
    }
    assert!(command.status().expect("engine runs").success());
    let report: serde_json::Value = serde_json::from_str(&fs::read_to_string(&out).expect("report")).expect("json");
    report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|finding| {
            let file = finding["file"]
                .as_str()
                .expect("file")
                .rsplit(['/', '\\'])
                .next()
                .expect("name");
            format!(
                "{file}:{} {}",
                finding["line"],
                finding["message"].as_str().expect("message")
            )
        })
        .collect()
}

/// The findings with these names on one entry of the class path.
fn on(files: &[&str], names: &[&str]) -> Vec<String> {
    let folder = folder();
    let entry = holding(&folder, "library", names);
    let found = found(files, Some(vec![entry]), &folder);
    let _ = fs::remove_dir_all(folder);
    found
}

fn with(more: &[&'static str]) -> Vec<&'static str> {
    ASKING.iter().chain(more).copied().collect()
}

#[test]
fn an_application_without_a_provider_is_reported_once_on_its_class() {
    let found = on(&ASKING, &[BOOT, SPRING_6]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].starts_with("Application.java:7 "), "{found:?}");
    assert!(
        found[0].contains("(a parameter of `create` asks for it): its class path has no Bean Validation provider"),
        "{found:?}"
    );
    assert_eq!(on(&ASKING, &[BOOT]).len(), 1);
}

#[test]
fn a_provider_counts_only_for_the_namespace_spring_reads() {
    assert!(on(&ASKING, &[BOOT, SPRING_6, JAKARTA]).is_empty());
    assert!(on(&ASKING, &[BOOT, SPRING_6, JAKARTA, JAVAX]).is_empty());
    assert!(on(&ASKING, &[BOOT, JAVAX]).is_empty());
    let found = on(&ASKING, &[BOOT, SPRING_6, JAVAX]);
    assert_eq!(found.len(), 1, "{found:?}");
    let older = on(&ASKING, &[BOOT, JAKARTA]);
    assert_eq!(older.len(), 1, "{older:?}");
    assert!(
        older[0].contains("`library` provides only `jakarta.validation`"),
        "{older:?}"
    );
    assert!(
        found[0].contains("`library` provides only `javax.validation`"),
        "{found:?}"
    );
}

#[test]
fn every_entry_of_the_class_path_is_read() {
    let folder = folder();
    let entries = vec![
        holding(&folder, "boot", &[BOOT, SPRING_6]),
        folder.join("not-built.jar"),
        holding(&folder, "validator", &[JAKARTA]),
    ];
    assert!(found(&ASKING, Some(entries.clone()), &folder).is_empty());
    assert_eq!(found(&ASKING, Some(entries[..2].to_vec()), &folder).len(), 1);
    fs::write(folder.join("broken.jar"), "not a jar").expect("file");
    assert!(
        found(
            &ASKING,
            Some(vec![entries[0].clone(), folder.join("broken.jar")]),
            &folder
        )
        .is_empty()
    );
    assert!(found(&ASKING, None, &folder).is_empty());
    let _ = fs::remove_dir_all(folder);
}

#[test]
fn jars_and_zips_are_read() {
    let folder = folder();
    let archive = |name: &str, held: &[&str]| {
        let entry = folder.join(name);
        let mut writer = zip::ZipWriter::new(fs::File::create(&entry).expect("jar"));
        for name in held {
            writer
                .start_file(*name, zip::write::SimpleFileOptions::default())
                .expect("entry");
        }
        writer.finish().expect("jar");
        entry
    };
    let boot = archive("boot.jar", &[BOOT, SPRING_6]);
    let starter = archive("starter.jar", &["META-INF/MANIFEST.MF"]);
    assert_eq!(found(&ASKING, Some(vec![boot.clone(), starter]), &folder).len(), 1);
    for name in ["validator.jar", "validator.JAR", "validator.zip"] {
        let entries = vec![boot.clone(), archive(name, &[JAKARTA])];
        assert!(found(&ASKING, Some(entries), &folder).is_empty(), "{name}");
    }
    let _ = fs::remove_dir_all(folder);
}

#[test]
fn only_an_application_that_asks_for_a_constraint_is_reported() {
    let missing = [BOOT, SPRING_6];
    assert!(on(&ASKING, &[SPRING_6]).is_empty());
    assert!(on(&ASKING[1..], &missing).is_empty());
    assert!(
        on(
            &["Application.java", "OrderController.java", "PlainRequest.java"],
            &missing
        )
        .is_empty()
    );
    assert!(
        on(
            &["Application.java", "OrderRequest.java", "UncheckedService.java"],
            &missing
        )
        .is_empty()
    );
    assert_eq!(on(&["Application.java", "OrderService.java"], &missing).len(), 1);
    assert!(on(&["Application.java", "Settings.java"], &missing).is_empty());
}

#[test]
fn an_own_validator_or_a_server_deployment_keeps_it_silent() {
    let missing = [BOOT, SPRING_6];
    assert!(on(&with(&["ServerInitializer.java"]), &missing).is_empty());
    assert!(on(&with(&["OwnValidator.java"]), &missing).is_empty());
    assert!(on(&with(&["BinderValidator.java"]), &missing).is_empty());
    assert!(on(&with(&["GeneratedValidator.java"]), &missing).is_empty());
}
