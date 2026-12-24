use super::facts;
use crate::rust::context::Listed;

const KINDS: &str = "pub enum Method { Card, Cash, Paypal, Voucher(u8) }\n";

/// The groups each function of the sources decides, as `function: group group`.
fn decided(name: &str, sources: &[(&str, &str)]) -> Vec<String> {
    let folder = std::env::temp_dir().join(format!("nitpicker-design-{name}-{}", std::process::id()));
    std::fs::create_dir_all(folder.join("src")).expect("folder");
    std::fs::write(folder.join("Cargo.toml"), "[package]\nname = \"shop\"\nedition = \"2021\"\n").expect("manifest");
    let listed: Vec<Listed> = sources
        .iter()
        .map(|(file, text)| {
            std::fs::write(folder.join("src").join(file), text).expect("source");
            Listed { path: folder.join("src").join(file), shown: (*file).to_string() }
        })
        .collect();
    let design = serde_json::to_value(facts(&listed)).expect("json");
    std::fs::remove_dir_all(&folder).expect("removed");
    let mut found: Vec<String> = design["callables"]
        .as_array()
        .expect("callables")
        .iter()
        .flat_map(|callable| {
            callable["decisions"].as_array().expect("decisions").iter().map(move |decision| {
                let groups: Vec<String> = decision["groups"].as_array().expect("groups").iter().map(|group| group.to_string()).collect();
                format!("{}: {}", callable["name"].as_str().expect("name"), groups.join(" "))
            })
        })
        .collect();
    found.sort();
    found
}

#[test]
fn an_or_pattern_of_whole_variants_is_a_decision_wherever_the_enum_is_named_from() {
    let lib = format!("mod pay;\n{KINDS}impl Method {{ fn online(&self) -> bool {{ matches!(self, Self::Card | Self::Paypal) }} }}\n");
    let pay = "use crate::Method;\nfn fee(method: Method) -> u8 { match method { Method::Card | Method::Paypal => 2, Method::Voucher(_) | Method::Cash => 0 } }\n";
    assert_eq!(
        decided("named", &[("lib.rs", &lib), ("pay.rs", pay)]),
        vec![r#"Method::online: ["Card","Paypal"]"#, r#"fee: ["Card","Paypal"] ["Cash","Voucher"]"#]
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
