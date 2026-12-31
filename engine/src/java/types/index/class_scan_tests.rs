//! The one class scan finds the same marks, guards and wildcard names as a read per query does, on jars, a multi-release
//! jar's versioned entries, a class folder and the JDK (#4381).
use super::super::project::build;
use super::super::super_wildcards;
use super::noted::{mentions_guard, mentions_marks};
use super::{ClassInfo, Known, Marked, TypeIndex, classfile, jdk_class, read_bytes};
use crate::engine::source::SourceFile;
use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};

const SOURCE: &str = "package p;\nclass Use { void m() {} }\n";

const LIBRARY: &[(&str, &str)] = &[
    (
        "com/google/errorprone/annotations/InlineMe.java",
        "package com.google.errorprone.annotations;\npublic @interface InlineMe { String replacement(); }\n",
    ),
    (
        "com/google/errorprone/annotations/RestrictedApi.java",
        "package com.google.errorprone.annotations;\npublic @interface RestrictedApi { String explanation(); }\n",
    ),
    (
        "com/google/errorprone/annotations/Immutable.java",
        "package com.google.errorprone.annotations;\n@java.lang.annotation.Retention(java.lang.annotation.RetentionPolicy.RUNTIME)\npublic @interface Immutable {}\n",
    ),
    (
        "com/google/errorprone/annotations/ImmutableTypeParameter.java",
        "package com.google.errorprone.annotations;\n@java.lang.annotation.Target(java.lang.annotation.ElementType.TYPE_PARAMETER)\n@java.lang.annotation.Retention(java.lang.annotation.RetentionPolicy.RUNTIME)\npublic @interface ImmutableTypeParameter {}\n",
    ),
    (
        "com/google/errorprone/annotations/concurrent/GuardedBy.java",
        "package com.google.errorprone.annotations.concurrent;\n@java.lang.annotation.Retention(java.lang.annotation.RetentionPolicy.CLASS)\npublic @interface GuardedBy { String value(); }\n",
    ),
    (
        "l/Marks.java",
        "package l;\nimport com.google.errorprone.annotations.*;\npublic class Marks {\n  @InlineMe(replacement = \"x\") public void inlined() {}\n  @RestrictedApi(explanation = \"x\") public void restricted() {}\n  @RestrictedApi(explanation = \"x\") public Marks() {}\n  public <@ImmutableTypeParameter T> void held(T t) {}\n}\n",
    ),
    (
        "l/Frozen.java",
        "package l;\n@com.google.errorprone.annotations.Immutable\npublic interface Frozen {}\n",
    ),
    (
        "l/Holder.java",
        "package l;\npublic class Holder<@com.google.errorprone.annotations.ImmutableTypeParameter T> {}\n",
    ),
    (
        "l/Locked.java",
        "package l;\nimport com.google.errorprone.annotations.concurrent.GuardedBy;\npublic class Locked {\n  @GuardedBy(\"this\") public int count;\n  @GuardedBy(\"this\") public void bump() {}\n}\n",
    ),
    ("l/Box.java", "package l;\npublic class Box<T extends Number> {}\n"),
    (
        "l/Wild.java",
        "package l;\npublic class Wild<U> {\n  public void take(Box<? super U> items) {}\n  public Box<? super U> order;\n}\n",
    ),
    ("l/Plain.java", "package l;\npublic class Plain { public int value; }\n"),
    (
        "v/Only.java",
        "package v;\npublic class Only {\n  @com.google.errorprone.annotations.InlineMe(replacement = \"z\") public void versionedInlined() {}\n  @com.google.errorprone.annotations.concurrent.GuardedBy(\"this\") public int versionedCount;\n}\n",
    ),
    (
        "f/Loose.java",
        "package f;\npublic class Loose {\n  @com.google.errorprone.annotations.InlineMe(replacement = \"y\") public void looseInlined() {}\n}\n",
    ),
];

fn javac(dir: &Path) -> PathBuf {
    let sources = dir.join("src");
    let classes = dir.join("classes");
    let paths: Vec<PathBuf> = LIBRARY
        .iter()
        .map(|(path, text)| {
            let path = sources.join(path);
            std::fs::create_dir_all(path.parent().expect("folder")).expect("folder");
            std::fs::write(&path, text).expect("source");
            path
        })
        .collect();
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

fn jar(path: &Path, entries: &[(String, Vec<u8>)]) {
    let mut writer = zip::ZipWriter::new(std::fs::File::create(path).expect("jar"));
    let options = zip::write::SimpleFileOptions::default();
    for (name, bytes) in entries {
        writer.start_file(name, options).expect("entry");
        writer.write_all(bytes).expect("bytes");
    }
    writer.finish().expect("written");
}

/// A jar of the annotations and `l`, a multi-release jar with `Locked`, `Marks` and `Wild` again and `v.Only` alone under
/// `META-INF/versions`, and a class folder with `f`.
fn class_path(dir: &Path) -> Vec<PathBuf> {
    let classes = javac(dir);
    let entry = |name: &str| (name.to_string(), std::fs::read(classes.join(name)).expect("class"));
    let library: Vec<(String, Vec<u8>)> = walkdir::WalkDir::new(&classes)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|found| found.path().extension().is_some_and(|extension| extension == "class"))
        .map(|found| {
            found
                .path()
                .strip_prefix(&classes)
                .expect("inside")
                .to_string_lossy()
                .replace('\\', "/")
        })
        .filter(|name| !name.starts_with("f/") && !name.starts_with("v/"))
        .map(|name| entry(&name))
        .collect();
    jar(&dir.join("library.jar"), &library);
    let versioned = ["l/Locked.class", "l/Marks.class", "l/Wild.class", "v/Only.class"]
        .map(|name| (format!("META-INF/versions/11/{name}"), entry(name).1));
    jar(&dir.join("release.jar"), &versioned);
    let folder = dir.join("folder");
    std::fs::create_dir_all(folder.join("f")).expect("folder");
    std::fs::copy(classes.join("f/Loose.class"), folder.join("f/Loose.class")).expect("copied");
    vec![dir.join("library.jar"), dir.join("release.jar"), folder]
}

/// The marks as the read of their own found them, serially.
fn marks_alone(index: &TypeIndex) -> Marked {
    let mut found = Marked::default();
    let from_jdk = |name: &str| {
        let mut jdk = index.classes.parts().filter(|(_, jdk)| *jdk);
        jdk.any(|(part, _)| part.get(name).is_some())
    };
    for (name, slot) in index.classes.iter() {
        match slot {
            Known::Ready(class) => found.add(class),
            Known::Later(stored)
                if !from_jdk(name) && read_bytes(&stored.origin).is_some_and(|bytes| mentions_marks(&bytes)) =>
            {
                found.add(index.get(name).expect("parsed"));
            }
            Known::Later(..) => {}
        }
    }
    for bytes in index
        .versioned()
        .filter_map(|stored| read_bytes(&stored.origin))
        .filter(|bytes| mentions_marks(bytes))
    {
        found.add(&classfile::parse(&bytes, classfile::ParameterNames::Written).expect("parsed"));
    }
    found
}

/// The guards as the read of their own found them, serially.
fn guards_alone(index: &TypeIndex) -> HashSet<String> {
    let mut found = HashSet::new();
    let add = |class: &ClassInfo, found: &mut HashSet<String>| {
        found.extend(
            class
                .fields
                .iter()
                .filter(|field| !field.guards.is_empty())
                .map(|field| field.name.clone()),
        );
        found.extend(
            class
                .methods
                .iter()
                .filter(|method| !method.detail.guards.is_empty())
                .map(|method| method.name.clone()),
        );
    };
    for (name, slot) in index.classes.iter() {
        match slot {
            Known::Ready(class) => add(class, &mut found),
            Known::Later(stored)
                if !jdk_class(name) && read_bytes(&stored.origin).is_some_and(|bytes| mentions_guard(&bytes)) =>
            {
                add(index.get(name).expect("parsed"), &mut found);
            }
            Known::Later(..) => {}
        }
    }
    found
}

fn sorted(names: &HashSet<String>) -> Vec<&String> {
    let mut names: Vec<&String> = names.iter().collect();
    names.sort();
    names
}

fn same_marks(scanned: &Marked, alone: &Marked) {
    assert_eq!(sorted(&scanned.inline_me), sorted(&alone.inline_me));
    assert_eq!(sorted(&scanned.restricted), sorted(&alone.restricted));
    assert_eq!(sorted(&scanned.immutable_uses), sorted(&alone.immutable_uses));
    assert_eq!(scanned.immutable_interface, alone.immutable_interface);
}

fn project(classpath: Vec<PathBuf>) -> super::super::project::JavaProject {
    let options = crate::java::settings::Settings {
        classpath,
        ..Default::default()
    }
    .options();
    let tree = crate::engine::runner::parse_text(SOURCE, &crate::java::Java).expect("parses");
    let names = crate::java::grammar::names::escaped(SOURCE, &tree);
    let file = SourceFile {
        path: "p/Use.java".to_string(),
        text: SOURCE.to_string(),
        tree,
        names,
        lone_returns: Vec::new(),
        above: Default::default(),
        patterns: Default::default(),
    };
    build(std::slice::from_ref(&file), &options)
}

/// Removes the fixture's folder at the end, whatever happens; the index reads the class folder's files lazily.
struct Removed(PathBuf);

impl Drop for Removed {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn the_one_scan_finds_what_each_read_found_alone() {
    let dir = std::env::temp_dir().join(format!("nitpicker-engine-class-scan-{}", std::process::id()));
    let _removed = Removed(dir.clone());
    let entries = class_path(&dir);
    let mut whole = project(entries.clone());
    let folder_only = project(entries[2..].to_vec());
    let index = &whole.index;
    assert!(index.versioned().next().is_some() && index.wildcards_wanted());
    let alone = (
        marks_alone(index),
        guards_alone(index),
        super_wildcards::class_file_names(index),
    );
    for parallel in [true, false] {
        let fresh = project(entries.clone());
        for again in [false, true] {
            let scan = fresh.index.scan_now(parallel);
            same_marks(&scan.marked, &alone.0);
            assert_eq!(sorted(&scan.guarded), sorted(&alone.1), "again: {again}");
            let wildcards = scan.wildcards.expect("read").map(|names| (*names).clone());
            assert_eq!(wildcards, alone.2, "again: {again}");
        }
    }
    for name in ["inlined", "looseInlined", "versionedInlined"] {
        assert!(alone.0.inline_me.contains(name), "{name}");
    }
    assert!(alone.0.restricted.contains("restricted") && alone.0.restricted.contains("new Marks"));
    assert!(
        alone.0.immutable_uses.contains("Holder"),
        "{:?}",
        alone.0.immutable_uses
    );
    assert!(alone.0.immutable_uses.contains("held"), "{:?}", alone.0.immutable_uses);
    assert!(alone.0.immutable_interface);
    assert!(alone.1.contains("count") && alone.1.contains("bump") && !alone.1.contains("versionedCount"));
    let names = alone.2.as_ref().expect("placed");
    assert!(
        names.names.contains("take") && names.names.contains("order"),
        "{names:?}"
    );
    whole.index.manifest_paths = true;
    assert!(!whole.index.wildcards_wanted() && whole.index.scan_now(true).wildcards.is_none());
    let mut later = project(entries);
    later.index.manifest_paths = true;
    assert!(later.index.scan_now(true).wildcards.is_none());
    later.index.manifest_paths = false;
    let scan = later.index.scan_now(true);
    same_marks(&scan.marked, &alone.0);
    assert_eq!(scan.wildcards.expect("read").map(|names| (*names).clone()), alone.2);
    let scan = folder_only.index.scan_now(true);
    assert!(scan.guarded.is_empty() && scan.marked.inline_me.contains("looseInlined"));
}
