use super::compiled::{Owner, all};

#[test]
fn every_form_of_the_table_compiles_and_belongs_to_one_of_the_rules() {
    assert!(!all().is_empty());
    assert!(
        all()
            .iter()
            .all(|entry| [super::FULL_LIST, super::KEY_LIST, super::FULL_SPLIT].contains(&entry.pair.rule.as_str()))
    );
}

#[test]
fn a_cheaper_form_names_the_methods_the_library_must_have() {
    let needs = |id: &str| {
        let entry = all().iter().find(|entry| entry.pair.id == id).expect("entry");
        entry
            .needs
            .iter()
            .map(|(owner, method)| match owner {
                Owner::Hole(name) => format!("${name}.{method}"),
                Owner::Global(name) => format!("{name}.{method}"),
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(needs("filter-last"), ["$LIST.findLast"]);
    assert_eq!(needs("object-keys-includes"), ["Object.hasOwn"]);
}
