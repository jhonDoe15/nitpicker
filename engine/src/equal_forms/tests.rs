use super::{Pair, Place, read};
use crate::custom::language::{java, rust};
use serde::Deserialize;

#[derive(Deserialize, PartialEq, Eq, Debug)]
#[serde(rename_all = "kebab-case")]
enum Sample {
    List,
    Silent,
}

const ROW: &str = r#"{"id":"one","rule":"r","forms":[{"slow":"$LIST.a($F).b()","fast":"$LIST.c($F)"}],
  "where":{"$LIST":["list"],"$F":["silent"]},
  "cost":{"slow":{"lists":1,"reads":"all"},"fast":{"lists":0,"reads":"until-answer"}},"message":"Use $LIST."}"#;

fn read_rows(rows: &str) -> Result<Vec<Pair<Sample>>, String> {
    read(&format!(r#"{{"pairs":[{rows}]}}"#))
}

fn problem(rows: &str) -> String {
    read_rows(rows).err().expect("a problem")
}

#[test]
fn a_row_is_read_with_its_conditions_and_place() {
    let pairs = read_rows(ROW).expect("table");
    assert_eq!(pairs[0].conditions["$LIST"], [Sample::List]);
    assert_eq!(pairs[0].place, Place::Anywhere);
    let repeated = read_rows(&ROW.replace(r#""rule":"r","#, r#""rule":"r","place":"repeated","#)).expect("table");
    assert_eq!(repeated[0].place, Place::Repeated);
}

#[test]
fn a_condition_the_language_does_not_know_is_an_error() {
    assert!(problem(&ROW.replace("silent", "quick")).contains("unknown variant `quick`"));
}

#[test]
fn a_key_the_format_does_not_know_is_an_error() {
    assert!(problem(&ROW.replace(r#""rule""#, r#""since":1,"rule""#)).contains("unknown field `since`"));
}

#[test]
fn two_rows_with_one_id_are_an_error() {
    assert_eq!(problem(&format!("{ROW},{ROW}")), "one: the id is used twice");
}

#[test]
fn a_hole_without_conditions_is_an_error() {
    assert_eq!(
        problem(&ROW.replace(r#","$F":["silent"]"#, "")),
        "one: `where` must name exactly the holes of `$LIST.a($F).b()`"
    );
}

#[test]
fn a_hole_only_the_faster_form_has_is_an_error() {
    assert_eq!(
        problem(&ROW.replace("$LIST.c($F)", "$LIST.c($G)")),
        "one: `$LIST.c($G)` has a hole the slower form lacks"
    );
}

#[test]
fn a_message_with_an_unknown_hole_is_an_error() {
    assert_eq!(
        problem(&ROW.replace("Use $LIST.", "Use $MAP.")),
        "one: the message names an unknown hole"
    );
}

#[test]
fn a_key_that_is_no_hole_is_an_error() {
    assert_eq!(
        problem(&ROW.replace(r#""$F":["silent"]"#, r#""$F":["silent"],"list":[]"#)),
        "one: a key of `where` is not a hole such as $LIST"
    );
}

#[test]
fn a_row_without_forms_is_an_error() {
    assert_eq!(
        problem(&ROW.replace(r#"{"slow":"$LIST.a($F).b()","fast":"$LIST.c($F)"}"#, "")),
        "one: it has no forms"
    );
}

#[test]
fn a_form_that_is_not_cheaper_is_an_error() {
    let same = ROW.replace(
        r#""fast":{"lists":0,"reads":"until-answer"}"#,
        r#""fast":{"lists":1,"reads":"all"}"#,
    );
    assert_eq!(problem(&same), "one: the second form is not cheaper");
    let traded = ROW.replace(
        r#""slow":{"lists":1,"reads":"all"}"#,
        r#""slow":{"lists":1,"reads":"one"}"#,
    );
    assert_eq!(problem(&traded), "one: the second form is not cheaper");
}

#[test]
fn a_table_for_java_and_one_for_rust_have_the_same_shape() {
    let row = |slow: &str, fast: &str| ROW.replace("$LIST.a($F).b()", slow).replace("$LIST.c($F)", fast);
    let java_row = row(
        "$LIST.stream().filter($F).findFirst().isPresent()",
        "$LIST.stream().anyMatch($F)",
    );
    let rust_row = row("$LIST.iter().filter($F).next().is_some()", "$LIST.iter().any($F)");
    let forms = |rows: &str| read_rows(rows).expect("table").remove(0).forms.remove(0);
    let (java_form, rust_form) = (forms(&java_row), forms(&rust_row));
    assert!(java::pattern(&java_form.slow).is_ok() && java::pattern(&java_form.fast).is_ok());
    assert!(rust::pattern(&rust_form.slow).is_ok() && rust::pattern(&rust_form.fast).is_ok());
}
