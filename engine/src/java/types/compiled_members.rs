//! The members Lombok wrote, from the build's class files into the type index: methods and fields marked
//! `@lombok.Generated` and the member classes Lombok wrote whole, such as builders.
use super::compiled::{ACC_PRIVATE, CompiledClass};
use super::index::TypeIndex;
use super::model::{ClassInfo, Field, flag};
use std::collections::HashMap;

const ACC_SYNTHETIC: u16 = 0x1000;

/// Adds to a source class the methods Lombok wrote that the source does not declare, and gives the accessors read
/// from the source the nullness annotations Lombok copied onto them. The type index reads the
/// methods of a class file that are neither private nor synthetic, in class-file order. The default constructor
/// the source implies goes when the class file has no constructor without arguments: Lombok wrote another.
pub fn add_written(info: &mut ClassInfo, class: &CompiledClass) {
    add_written_fields(info, class);
    let Some(read) = &class.info else { return };
    let listed = class.methods.iter().filter(|method| method.access & (ACC_PRIVATE | ACC_SYNTHETIC) == 0 && method.name != "<clinit>");
    for (compiled, method) in listed.zip(&read.methods) {
        if !compiled.generated {
            continue;
        }
        match info.methods.iter_mut().find(|other| other.name == method.name && other.parameters == method.parameters) {
            Some(known) => {
                known.flags |= method.flags & (flag::NULLABLE | flag::NULLABLE_VARARGS);
                known.nullable_parameters |= method.nullable_parameters;
            }
            None => info.methods.push(method.clone()),
        }
    }
    let inner = class.nested.is_some_and(|access| access & super::compiled::ACC_STATIC == 0);
    let no_arguments = class.methods.iter().any(|method| {
        method.name == "<init>" && super::compiled::shown_parameters(&method.descriptor).len() == usize::from(inner)
    });
    if !no_arguments {
        info.methods.retain(|method| method.name != "<init>" || !method.parameters.is_empty());
    }
}

/// Adds the fields Lombok wrote (`@lombok.Generated`, such as the logger of `@Log`, `@Slf4j` or `@Log4j2`) that the
/// source does not declare, typed and flagged from the class file. The type index's class-file reader skips private
/// fields, and loggers are private.
fn add_written_fields(info: &mut ClassInfo, class: &CompiledClass) {
    use super::compiled::{ACC_FINAL, ACC_PROTECTED, ACC_PUBLIC, ACC_STATIC};
    for written in class.fields.iter().filter(|field| field.generated && field.access & ACC_SYNTHETIC == 0) {
        if info.fields.iter().any(|field| field.name == written.name) {
            continue;
        }
        let Some(kind) = super::classfile::descriptor_type(&written.descriptor) else { continue };
        let generic = written.signature.as_deref().and_then(super::classfile::descriptor_type).unwrap_or_else(|| kind.clone());
        let bits = [(ACC_FINAL, flag::FINAL), (ACC_PUBLIC, flag::PUBLIC), (ACC_PROTECTED, flag::PROTECTED), (ACC_STATIC, flag::STATIC)];
        let flags = bits.iter().filter(|(access, _)| written.access & access != 0).map(|(_, bit)| bit).sum::<u32>();
        info.fields.push(Field {
            name: written.name.clone(),
            kind,
            generic,
            constant: None,
            number: None,
            fixed: None,
            strict: false,
            is_private: written.access & ACC_PRIVATE != 0,
            mock: false,
            annotations: written.annotations.clone(),
            guards: Vec::new(),
            folded: None,
            null_constant: false,
            type_marks: Vec::new(),
            flags,
        });
    }
}

/// Puts the member classes Lombok wrote, at any depth, into the type index under their index names.
pub fn add_written_classes(index: &mut TypeIndex, compiled: &HashMap<String, CompiledClass>, binaries: &mut HashMap<String, String>) {
    let mut pending: Vec<(String, String)> = binaries.iter().map(|(binary, name)| (binary.clone(), name.clone())).collect();
    while let Some((binary, name)) = pending.pop() {
        let Some(class) = compiled.get(&binary) else { continue };
        for member in &class.members {
            let Some(written) = compiled.get(member).filter(|written| written.generated) else { continue };
            let Some(info) = written.info.clone() else { continue };
            let simple = member.rsplit('$').next().unwrap_or(member);
            let named = format!("{name}.{simple}");
            if binaries.contains_key(member) || index.get(&named).is_some() {
                continue;
            }
            index.put(ClassInfo { name: named.clone(), ..info });
            binaries.insert(member.clone(), named.clone());
            pending.push((member.clone(), named));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::model::Type;

    fn audit() -> CompiledClass {
        let classes = super::super::compiled::read(&[std::path::PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/errorprone-lombok-members-classes"
        ))]);
        classes["crew.Audit"].clone()
    }

    fn info() -> ClassInfo {
        ClassInfo { name: "crew.Audit".to_string(), ..ClassInfo::default() }
    }

    #[test]
    fn takes_the_logger_lombok_wrote_from_the_class_file() {
        let mut info = info();
        add_written(&mut info, &audit());
        assert_eq!(info.fields.len(), 1);
        let log = &info.fields[0];
        assert_eq!(log.name, "log");
        assert_eq!(log.kind, Type::class("java.util.logging.Logger"));
        assert_eq!(log.generic, log.kind);
        assert!(log.is_private);
        assert_eq!(log.flags, flag::STATIC | flag::FINAL);
    }

    #[test]
    fn keeps_a_field_the_source_declares() {
        let mut info = info();
        let logger = Type::class("org.slf4j.Logger");
        info.fields.push(Field {
            name: "log".to_string(),
            kind: logger.clone(),
            generic: logger,
            constant: None,
            number: None,
            fixed: None,
            strict: false,
            is_private: true,
            mock: false,
            annotations: Vec::new(),
            guards: Vec::new(),
            folded: None,
            null_constant: false,
            type_marks: Vec::new(),
            flags: flag::STATIC | flag::FINAL,
        });
        add_written(&mut info, &audit());
        assert_eq!(info.fields.len(), 1);
        assert_eq!(info.fields[0].kind, Type::class("org.slf4j.Logger"));
    }
}
