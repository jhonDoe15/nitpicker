//! The members Lombok wrote, from the build's class files into the type index: methods and fields marked
//! `@lombok.Generated` and the member classes Lombok wrote whole, such as builders.
use super::compiled::{ACC_PRIVATE, CompiledClass, CompiledMethod};
use super::index::TypeIndex;
use super::model::{ClassInfo, Detail, Field, Method, MethodParts, flag};
use std::collections::HashMap;

const ACC_SYNTHETIC: u16 = 0x1000;

/// Adds to a source class the methods Lombok wrote that the source does not declare, marked `Detail::generated`, and
/// gives the methods the source declares the nullness annotations Lombok copied onto them. The class file is what
/// javac saw, `lombok.config` and the Lombok version included, so it replaces the accessors, `equals` and `hashCode`
/// that `types/lombok.rs` re-derived from the annotations, and those it does not hold go. A re-derived method is
/// matched by name and parameter count, since the field type it came from can differ from what javac erased, and its
/// parameter names stay when the class file has none. The type index reads the methods of a class file that are
/// neither private nor synthetic, in class-file order: a private accessor Lombok wrote stays as re-derived. The
/// default constructor the source implies goes when the class file has no constructor without arguments: Lombok wrote
/// another.
pub fn add_written(info: &mut ClassInfo, class: &CompiledClass) {
    add_written_fields(info, class);
    let Some(read) = &class.info else { return };
    add_written_methods(info, class, written_methods(class, &read.methods));
    let inner = class
        .nested
        .is_some_and(|access| access & super::compiled::ACC_STATIC == 0);
    let no_arguments = class.methods.iter().any(|method| {
        method.name == "<init>" && super::compiled::shown_parameters(&method.descriptor).len() == usize::from(inner)
    });
    if !no_arguments {
        info.methods
            .retain(|method| method.name != "<init>" || !method.parameters.is_empty());
    }
    let own = super::model::Type::class(&info.name);
    let setter =
        |method: &Method| !method.is_static && super::model::setter_name(&method.name) && method.returns != own;
    info.setter_like = info.methods.iter().any(setter);
}

/// The methods Lombok wrote, as the class file gives them.
fn written_methods(class: &CompiledClass, read: &[Method]) -> Vec<Method> {
    let listed = class
        .methods
        .iter()
        .filter(|method| method.access & (ACC_PRIVATE | ACC_SYNTHETIC) == 0 && method.name != "<clinit>");
    listed
        .zip(read)
        .filter(|(compiled, _)| compiled.generated)
        .map(|(_, method)| {
            Method::from(MethodParts {
                detail: Detail {
                    generated: true,
                    ..method.detail.clone()
                },
                ..method.clone().into_parts()
            })
        })
        .collect()
}

/// Puts the methods Lombok wrote in the place of the ones derived from its annotations.
fn add_written_methods(info: &mut ClassInfo, class: &CompiledClass, written: Vec<Method>) {
    let held = |method: &Method| {
        let arity = |compiled: &CompiledMethod| super::compiled::shown_parameters(&compiled.descriptor).len();
        class
            .methods
            .iter()
            .any(|compiled| compiled.name == method.name && arity(compiled) == method.parameters.len())
    };
    let mut re_derived_names: HashMap<(String, usize), Vec<String>> = HashMap::new();
    info.methods.retain(|method| {
        if !method.detail.generated {
            return true;
        }
        let count = method.parameters.len();
        let replaced = written
            .iter()
            .any(|other| other.name == method.name && other.parameters.len() == count);
        if replaced {
            re_derived_names.insert((method.name.clone(), count), method.names.clone());
        }
        !replaced && held(method)
    });
    for mut method in written {
        if let Some(known) = info
            .methods
            .iter_mut()
            .find(|other| other.name == method.name && other.parameters == method.parameters)
        {
            known.flags |= method.flags & (flag::NULLABLE | flag::NULLABLE_VARARGS);
            known.nullable_parameters |= method.nullable_parameters;
        } else {
            let kept = re_derived_names.remove(&(method.name.clone(), method.parameters.len()));
            if method.names.is_empty() {
                method.names = kept.unwrap_or_default();
            }
            info.methods.push(method);
        }
    }
}

/// Adds the fields Lombok wrote (`@lombok.Generated`, such as the logger of `@Log`, `@Slf4j` or `@Log4j2`) that the
/// source does not declare, typed and flagged from the class file. The type index's class-file reader skips private
/// fields, and loggers are private.
fn add_written_fields(info: &mut ClassInfo, class: &CompiledClass) {
    use super::compiled::{ACC_FINAL, ACC_PROTECTED, ACC_PUBLIC, ACC_STATIC};
    for written in class
        .fields
        .iter()
        .filter(|field| field.generated && field.access & ACC_SYNTHETIC == 0)
    {
        if info.fields.iter().any(|field| field.name == written.name) {
            continue;
        }
        let Some(kind) = super::classfile::descriptor_type(&written.descriptor) else {
            continue;
        };
        let generic = written
            .signature
            .as_deref()
            .and_then(super::classfile::descriptor_type)
            .unwrap_or_else(|| kind.clone());
        let bits = [
            (ACC_FINAL, flag::FINAL),
            (ACC_PUBLIC, flag::PUBLIC),
            (ACC_PROTECTED, flag::PROTECTED),
            (ACC_STATIC, flag::STATIC),
        ];
        let flags = bits
            .iter()
            .filter(|(access, _)| written.access & access != 0)
            .map(|(_, bit)| bit)
            .sum::<u32>();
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
pub fn add_written_classes(
    index: &mut TypeIndex,
    compiled: &HashMap<String, CompiledClass>,
    binaries: &mut HashMap<String, String>,
) {
    let mut pending: Vec<(String, String)> = binaries
        .iter()
        .map(|(binary, name)| (binary.clone(), name.clone()))
        .collect();
    while let Some((binary, name)) = pending.pop() {
        let Some(class) = compiled.get(&binary) else { continue };
        for member in &class.members {
            let Some(written) = compiled.get(member).filter(|written| written.generated) else {
                continue;
            };
            let Some(info) = written.info.clone() else { continue };
            let simple = member.rsplit('$').next().unwrap_or(member);
            let named = format!("{name}.{simple}");
            if binaries.contains_key(member) || index.get(&named).is_some() {
                continue;
            }
            index.put(ClassInfo {
                name: named.clone(),
                ..info
            });
            binaries.insert(member.clone(), named.clone());
            pending.push((member.clone(), named));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::classfile::ParameterNames;
    use super::super::model::Type;
    use super::*;

    fn audit() -> CompiledClass {
        let classes = super::super::compiled::read(
            &[std::path::PathBuf::from(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/tests/fixtures/errorprone-lombok-members-classes"
            ))],
            ParameterNames::Written,
        );
        classes["crew.Audit"].clone()
    }

    fn info() -> ClassInfo {
        ClassInfo {
            name: "crew.Audit".to_string(),
            ..ClassInfo::default()
        }
    }

    const CUSTOMER: &str = "shop.Customer";
    const GET_NAME: &str = "getName";
    const SET_NAME: &str = "setName";

    /// `shop.Customer` is `@Data` with a `@Nullable` field and a final one: Lombok wrote its accessors, `equals`,
    /// `hashCode`, `canEqual`, `toString` and a constructor taking the final field.
    fn customer() -> CompiledClass {
        let classes = super::super::compiled::read(
            &[std::path::PathBuf::from(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/tests/fixtures/errorprone-lombok-nullaway-classes"
            ))],
            ParameterNames::Written,
        );
        classes[CUSTOMER].clone()
    }

    /// Copies of the methods named `name` the class file holds, as `types/lombok.rs` would have re-derived them under
    /// `renamed`: private, with `names`.
    fn re_derived(class: &CompiledClass, name: &str, renamed: &str, names: &[&str]) -> Vec<Method> {
        let read = class
            .info
            .iter()
            .flat_map(|info| &info.methods)
            .filter(|method| method.name == name);
        read.map(|method| {
            let mut method = method.clone();
            method.name = renamed.to_string();
            method.names = names.iter().map(ToString::to_string).collect();
            method.detail.access = ACC_PRIVATE;
            method.detail.generated = true;
            method
        })
        .collect()
    }

    fn named<'a>(info: &'a ClassInfo, name: &str) -> Vec<&'a Method> {
        info.methods.iter().filter(|method| method.name == name).collect()
    }

    #[test]
    fn the_class_file_replaces_the_re_derived_accessors_and_drops_what_it_does_not_hold() {
        let class = customer();
        let mut info = ClassInfo {
            name: CUSTOMER.to_string(),
            ..ClassInfo::default()
        };
        let mut constructors = re_derived(&class, "<init>", "<init>", &[]);
        let mut declared = re_derived(&class, "getNickname", "getNickname", &[]);
        for constructor in &mut constructors {
            constructor.parameters.clear();
        }
        for method in constructors.iter_mut().chain(declared.iter_mut()) {
            method.detail.generated = false;
            method.flags = 0;
        }
        let object = vec![Type::class("java.lang.Object")];
        let setters = re_derived(&class, SET_NAME, SET_NAME, &["derived"]).into_iter();
        let setters: Vec<Method> = setters
            .map(|setter| {
                Method::from(MethodParts {
                    parameters: object.clone(),
                    ..setter.into_parts()
                })
            })
            .collect();
        info.methods = [
            constructors,
            re_derived(&class, GET_NAME, GET_NAME, &["kept"]),
            setters,
            re_derived(&class, GET_NAME, "getFullName", &[]),
            re_derived(&class, "nameLength", "nameLength", &[]),
            declared,
        ]
        .concat();
        add_written(&mut info, &class);
        assert!(named(&info, "getFullName").is_empty());
        assert!(
            named(&info, "<init>")
                .iter()
                .all(|constructor| !constructor.parameters.is_empty())
        );
        let getter = named(&info, GET_NAME);
        assert_eq!(getter.len(), 1);
        assert!(getter[0].detail.generated);
        assert_eq!(getter[0].detail.access & ACC_PRIVATE, 0);
        assert_eq!(getter[0].names, ["kept"]);
        let setter = named(&info, SET_NAME);
        assert_eq!(setter.len(), 1);
        assert_eq!(setter[0].names, ["name"]);
        assert_eq!(setter[0].parameters, [Type::class("java.lang.String")]);
        assert!(!named(&info, "getNickname")[0].detail.generated);
        assert!(named(&info, "canEqual")[0].detail.generated);
        assert!(named(&info, "nameLength")[0].detail.generated);
        assert!(info.setter_like);
    }

    #[test]
    fn without_the_methods_read_only_the_fields_are_added() {
        let class = CompiledClass { info: None, ..audit() };
        let mut info = info();
        add_written(&mut info, &class);
        assert_eq!(info.fields.len(), 1);
        assert!(info.methods.is_empty());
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
