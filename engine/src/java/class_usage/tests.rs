use super::class_names;

fn class_file(constants: &[&[u8]]) -> Vec<u8> {
    let mut bytes = vec![0xca, 0xfe, 0xba, 0xbe, 0, 0, 0, 65];
    bytes.extend(u16::try_from(constants.len() + 1).unwrap().to_be_bytes());
    for text in constants {
        bytes.push(1);
        bytes.extend(u16::try_from(text.len()).unwrap().to_be_bytes());
        bytes.extend(*text);
    }
    bytes
}

#[test]
fn reads_names_and_descriptor_names_from_the_constant_pool() {
    let names = class_names::of(&class_file(&[b"(Lorg/a/B;I)V", b"java/lang/Object", b"plain"]));

    let mut names: Vec<_> = names.iter().map(String::as_str).collect();
    names.sort_unstable();
    assert_eq!(names, ["Lorg/a/B.class", "java/lang/Object.class", "org/a/B.class"]);
}

#[test]
fn reads_any_byte_of_a_file_that_is_no_class() {
    let names = class_names::of(b"x Lorg/a/B; y");

    assert!(names.contains("org/a/B.class") && names.contains("rg/a/B.class"));
}
