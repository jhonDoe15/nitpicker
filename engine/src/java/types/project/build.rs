//! The steps that fill the type index of a run and read what the project keeps beside it.
use super::class_objects::class_literals;
use super::declared::Declared;
use super::fields::{fields_where, fix_targets, integer_constants};
use super::{JavaProject, jdk, jdk_major, jdk_modules, module_entries};
use crate::engine::Options;
use crate::engine::source::SourceFile;
use crate::java::helpers::has_modifier;
use crate::java::settings::Settings;
use crate::java::types::classfile::ParameterNames;
use crate::java::types::compiled::CompiledClass;
use crate::java::types::field_uses::field_uses;
use crate::java::types::index::TypeIndex;
use crate::java::types::{compiled, compiled_members, lombok, super_wildcards, wildcard_names};
use std::collections::HashMap;
use std::time::Instant;

pub fn build(files: &[SourceFile], options: &Options) -> JavaProject {
    let java = Settings::of(options);
    let started = Instant::now();
    let mut index = selected_index(files, options);
    let entries = load(&mut index, java);
    let binaries_ms = started.elapsed().as_secs_f64() * 1e3;
    let declared = Declared::of(files);
    let sources = declared.announce(&mut index);
    // The member classes Lombok wrote whole go into the index before the source classes resolve their supertypes and
    // members: a written class can extend a builder Lombok wrote (a customized `@SuperBuilder`).
    let compiled =
        (java.lombok && !java.classes.is_empty()).then(|| compiled::read(&java.classes, index.parameter_names));
    let mut written = HashMap::new();
    if let Some(compiled) = &compiled {
        written = declared.binary_names();
        compiled_members::add_written_classes(&mut index, compiled, &mut written);
    }
    declared.describe(&mut index);
    let (compiled, binaries) = compiled.map_or_default(|compiled| {
        let binaries = compiled_fields(&mut index, &sources, &compiled, written);
        (compiled, binaries)
    });
    declared.mark_packages(&mut index);
    let checked = options.request.names("--checkreturnvalue-packages");
    index.checked_packages = checked.unwrap_or_else(|| declared.top_packages());
    eprintln!(
        "type index: {} binary classes from {entries} entries in {binaries_ms:.0} ms, {} source classes in {:.0} ms",
        index.binary_classes(),
        index.source_classes,
        started.elapsed().as_secs_f64() * 1e3 - binaries_ms
    );
    index.settle();
    let project = JavaProject {
        sources,
        compiled,
        binaries,
        ..JavaProject::default()
    };
    beside(project, index, &declared, options)
}

/// The project with what its rules ask besides the types.
fn beside(project: JavaProject, mut index: TypeIndex, declared: &Declared, options: &Options) -> JavaProject {
    let (files, scopes) = (declared.files, &declared.scopes);
    index.source_super_wildcards = super_wildcards::sources_unsafe(files, scopes, &index);
    index.source_wildcard_names = wildcard_names::collect(files, scopes, &index);
    let paths: Vec<&str> = files.iter().map(|file| file.path.as_str()).collect();
    let targets = fix_targets(files, scopes, &index);
    JavaProject {
        literals: class_literals(files, scopes, &index),
        encoding: options.encoding,
        volatiles: fields_where(files, scopes, |_, field, _| {
            field.kind() == "field_declaration" && has_modifier(field, "volatile")
        }),
        null_finals: fields_where(files, scopes, |_, field, declarator| {
            let fixed = field.kind() == "constant_declaration" || has_modifier(field, "final");
            let value = declarator.child_by_field_name("value");
            fixed && value.is_some_and(|value| value.kind() == "null_literal")
        }),
        numbers: integer_constants(files),
        extended: declared
            .names()
            .filter_map(|name| index.get(name)?.superclass.clone())
            .collect(),
        field_uses: field_uses(&paths, options.encoding, &index, &targets),
        class_folders: Settings::of(options)
            .classpath
            .iter()
            .filter(|entry| entry.is_dir())
            .cloned()
            .collect(),
        audit_classes: Settings::of(options).audit_calls.clone(),
        request: options.request.clone(),
        run: crate::engine::request::cache::next_number(),
        index,
        ..project
    }
}

/// An empty index with the settings of the request.
fn selected_index(files: &[SourceFile], options: &Options) -> TypeIndex {
    let java = Settings::of(options);
    let mut index = TypeIndex::sharing(options.request.looked.clone());
    let version = java.lombok_version.as_deref();
    index.lombok = java.lombok;
    index.lombok_shares_annotations = java.lombok && version.is_some_and(lombok::shares_annotations);
    index.android_compatible = java.android_compatible;
    index.test_only = options.test_only;
    index.reflective_writes = crate::java::context::role::test_writes(files);
    index.errorprone_checks = crate::java::selection::of(&options.request, "_ErrorProne");
    index.parameter_names = ParameterNames::of(&options.request);
    index.source_level = java.release.or(java.source).unwrap_or_else(jdk_major);
    index
}

/// Loads the class path, the module path and the JDK, and tells how many entries that is.
fn load(index: &mut TypeIndex, java: &Settings) -> usize {
    let modules = module_entries(&java.module_path);
    let entries = [modules.as_slice(), &java.classpath].concat();
    if let Some(view) = &java.spotbugs_classpath {
        // Modules stay visible: the flag names class path entries only.
        index.set_view(&[view.as_slice(), modules.as_slice()].concat());
    }
    index.load_binaries(&entries);
    index.load_modules(&modules);
    // An older release sees the library as it was then: the JDK keeps those signatures in `lib/ct.sym`.
    let signatures = jdk::jdk_home().join("lib").join("ct.sym");
    if java
        .release
        .is_some_and(|release| index.load_release(&signatures, release))
    {
        return entries.len();
    }
    let library = jdk_modules();
    index.load_jdk(&library);
    entries.len() + library.len()
}

/// Reads the class files of the source classes and gives their fields the access bits javac wrote: Lombok's
/// `@Value`, `@FieldDefaults` and `@UtilityClass` change them. Tells the index name of each class by binary name.
fn compiled_fields(
    index: &mut TypeIndex,
    sources: &HashMap<String, String>,
    compiled: &HashMap<String, CompiledClass>,
    written: HashMap<String, String>,
) -> HashMap<String, String> {
    let mut binaries = HashMap::new();
    for name in sources.keys() {
        let binary = crate::java::javac::binary(index, name);
        let (Some(class), Some(info)) = (compiled.get(&binary), index.get(name)) else {
            continue;
        };
        let mut info = info.clone();
        for field in &mut info.fields {
            if let Some(written) = class.field(&field.name) {
                (field.flags, field.is_private) = access(field.flags, written.access);
            }
        }
        compiled_members::add_written(&mut info, class);
        index.put(info);
        binaries.insert(binary, name.clone());
    }
    for (binary, name) in written.into_iter().filter(|(_, name)| !sources.contains_key(name)) {
        binaries.entry(binary).or_insert(name);
    }
    compiled_members::add_written_classes(index, compiled, &mut binaries);
    binaries
}

/// A field's flags with the access its class file gives it, and whether it is private.
fn access(flags: u32, written: u16) -> (u32, bool) {
    use crate::java::types::compiled::{ACC_FINAL, ACC_PRIVATE, ACC_PROTECTED, ACC_PUBLIC, ACC_STATIC};
    use crate::java::types::model::flag;
    let bits = [
        (ACC_FINAL, flag::FINAL),
        (ACC_PUBLIC, flag::PUBLIC),
        (ACC_PROTECTED, flag::PROTECTED),
        (ACC_STATIC, flag::STATIC),
    ];
    let mut flags = flags;
    for (access, bit) in bits {
        flags &= !bit;
        flags |= if written & access != 0 { bit } else { 0 };
    }
    (flags, written & ACC_PRIVATE != 0)
}
