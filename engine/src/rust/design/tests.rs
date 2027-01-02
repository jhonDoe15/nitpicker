use super::facts;
use crate::rust::context::Listed;
use crate::rust::test_modules::TestModules;

const KINDS: &str = "pub enum Method { Card, Cash, Paypal, Voucher(u8) }\n";

/// The groups each function of the sources decides, as `function: group group`.
fn decided(name: &str, sources: &[(&str, &str)]) -> Vec<String> {
    let folder = std::env::temp_dir().join(format!("nitpicker-design-{name}-{}", std::process::id()));
    std::fs::create_dir_all(folder.join("src")).expect("folder");
    std::fs::write(
        folder.join("Cargo.toml"),
        "[package]\nname = \"shop\"\nedition = \"2021\"\n",
    )
    .expect("manifest");
    let listed: Vec<Listed> = sources
        .iter()
        .map(|(file, text)| {
            std::fs::write(folder.join("src").join(file), text).expect("source");
            Listed::new(folder.join("src").join(file), (*file).to_string())
        })
        .collect();
    let design = serde_json::to_value(facts(&listed, &TestModules::of(&listed)).0).expect("json");
    std::fs::remove_dir_all(&folder).expect("removed");
    let mut found: Vec<String> = design["callables"]
        .as_array()
        .expect("callables")
        .iter()
        .flat_map(|callable| {
            callable["decisions"]
                .as_array()
                .expect("decisions")
                .iter()
                .map(move |decision| {
                    let groups: Vec<String> = decision["groups"]
                        .as_array()
                        .expect("groups")
                        .iter()
                        .map(ToString::to_string)
                        .collect();
                    let selects = if decision["selects"] == true { " selects" } else { "" };
                    format!(
                        "{}: {}{selects}",
                        callable["name"].as_str().expect("name"),
                        groups.join(" ")
                    )
                })
        })
        .collect();
    found.sort();
    found
}

#[test]
fn an_or_pattern_of_whole_variants_is_a_decision_wherever_the_enum_is_named_from() {
    let lib = format!(
        "mod pay;\n{KINDS}impl Method {{ fn online(&self) -> bool {{ matches!(self, Self::Card | Self::Paypal) }} }}\n"
    );
    let pay = "use crate::Method;\nfn fee(method: Method) -> u8 { match method { Method::Card | Method::Paypal => 2, Method::Voucher(_) | Method::Cash => 0 } }\n";
    assert_eq!(
        decided("named", &[("lib.rs", &lib), ("pay.rs", pay)]),
        vec![
            r#"Method::online: ["Card","Paypal"]"#,
            r#"fee: ["Card","Paypal"] ["Cash","Voucher"] selects"#
        ]
    );
}

#[test]
fn a_match_whose_arms_are_true_and_false_is_a_question() {
    let lib = format!(
        "{KINDS}fn a(m: Method) -> bool {{ match m {{ Method::Card | Method::Cash => true, _ => false }} }}
fn b(m: Method) -> bool {{ match m {{ Method::Card | Method::Cash => {{ /* paid */ return (true); }} _ => {{ false }} }} }}
fn c(m: Method) -> bool {{ match m {{ Method::Card | Method::Cash => true, _ => unreachable!() }} }}
fn d(m: Method) -> bool {{ match m {{ Method::Card | Method::Cash => true, _ => ask() }} }}
fn e(m: Method) -> bool {{ match m {{ Method::Card | Method::Cash => {{ log(); true }} _ => false }} }}
"
    );
    let grouped = r#"["Card","Cash"]"#;
    assert_eq!(
        decided("question", &[("lib.rs", &lib)]),
        vec![
            format!("a: {grouped}"),
            format!("b: {grouped}"),
            format!("c: {grouped}"),
            format!("d: {grouped} selects"),
            format!("e: {grouped} selects")
        ]
    );
}

#[test]
fn arms_that_look_into_a_variant_guard_or_do_nothing_say_nothing() {
    let lib = format!(
        "{KINDS}fn a(m: Method) -> u8 {{ match m {{ Method::Voucher(0) | Method::Cash => 1, _ => 2 }} }}
fn b(m: Method, on: bool) -> u8 {{ match m {{ Method::Card | Method::Cash if on => 1, _ => 2 }} }}
fn c(m: Method) {{ match m {{ Method::Card | Method::Cash => {{}} Method::Paypal | Method::Voucher(_) => unreachable!() }} }}
fn d(m: Option<u8>) -> u8 {{ match m {{ Option::Some(_) | Option::None => 1 }} }}
fn e(m: Method, on: bool) -> bool {{ matches!(m, Method::Card | Method::Cash if on) }}
#[cfg(test)]
mod tests {{ fn f(m: super::Method) -> bool {{ matches!(m, super::Method::Card | super::Method::Cash) }} }}
"
    );
    assert_eq!(decided("silent", &[("lib.rs", &lib)]), Vec::<String>::new());
}

#[test]
fn a_name_that_stands_for_two_enums_or_code_for_tests_only_says_nothing() {
    let other =
        "use crate::State;\nfn f(s: State) -> u8 { match s { State::On | State::Off => 1, State::Idle => 2 } }\n";
    let lib = "mod x;\npub enum State { On, Off, Idle }
fn local(s: u8) -> u8 { enum State { On, Off, Broken } match pick(s) { State::On | State::Off => 1, State::Broken => 2 } }
fn block(s: State) { #[cfg(test)] { let _ = matches!(s, State::On | State::Off); } }
fn arm(s: State) -> u8 { match s { #[cfg(test)] State::On | State::Off => 1, _ => 2 } }
fn panics(s: State) { match s { State::On | State::Off => std::unreachable!(), State::Idle => go() } }
";
    assert_eq!(
        decided("shadowed", &[("lib.rs", lib), ("x.rs", other)]),
        vec![r#"f: ["Off","On"] selects"#]
    );
    let twins =
        "mod x;\n#[cfg(unix)] pub enum State { On, Off, Idle }\n#[cfg(not(unix))] pub enum State { On, Off, Idle }\n";
    assert_eq!(
        decided("twins", &[("lib.rs", twins), ("x.rs", other)]),
        Vec::<String>::new()
    );
}

#[test]
fn a_function_with_thousands_of_statements_is_read_in_proportion_to_its_length() {
    let choice = "    match m { Method::Card | Method::Cash => go(1), _ => go(2) }\n";
    let lib = format!("{KINDS}fn long(m: Method) {{\n{}}}\n", choice.repeat(16_000));
    let started = std::time::Instant::now();

    let found = decided("long", &[("lib.rs", &lib)]);

    assert_eq!(found.len(), 16_000);
    let taken = started.elapsed();
    assert!(taken < std::time::Duration::from_secs(20), "took {taken:?}");
}
