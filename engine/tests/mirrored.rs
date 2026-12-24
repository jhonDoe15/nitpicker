use serde_json::Value;
use std::process::Command;

const PRICE: &str = "class Price {\n  static double total(double price, double rate) {\n    \
    double tax = price * rate;\n    return price + tax;\n  }\n}\n";

fn reported(case: &str, body: &str) -> usize {
    let root =
        std::env::temp_dir().join(format!("nitpicker-mirrored-{}-{case}", std::process::id()));
    let test = format!("class PriceTest {{\n  @Test void total() {{\n{body}\n  }}\n}}\n");
    let files = [
        ("src/main/java/Price.java", PRICE),
        ("src/test/java/PriceTest.java", &test),
    ];
    for (name, text) in files {
        let path = root.join(name);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("folders");
        std::fs::write(path, text).expect("file");
    }
    let list = root.join("files");
    std::fs::write(
        &list,
        "src/main/java/Price.java\nsrc/test/java/PriceTest.java\n",
    )
    .expect("list");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["mirrored-expectations", "--root"])
        .arg(&root)
        .arg("--files")
        .arg(list)
        .output()
        .expect("engine");
    std::fs::remove_dir_all(&root).expect("cleanup");
    let report: Value = serde_json::from_slice(&output.stdout).expect("report");
    report["findings"].as_array().expect("findings").len()
}

#[test]
fn a_formula_copied_into_the_expected_value_is_reported() {
    let inline = "double p = 100; double r = 0.17;\n\
        assertEquals(p + p * r, Price.total(p, r), 0.01);";
    assert_eq!(reported("inline", inline), 1);
    let fluent = "double expected = 100 + 100 * 0.17;\n\
        assertThat(Price.total(100, 0.17)).isEqualTo(expected);";
    assert_eq!(reported("fluent", fluent), 1);
}

#[test]
fn a_value_worked_out_another_way_is_silent() {
    for (case, body) in [
        (
            "literal",
            "assertEquals(117.0, Price.total(100, 0.17), 0.01);",
        ),
        (
            "oracle",
            "assertEquals(100 * 1.17, Price.total(100, 0.17), 0.01);",
        ),
        (
            "round-trip",
            "assertEquals(Price.total(100, 0.17), Price.total(100, 0.17));",
        ),
        (
            "reassigned",
            "double expected = 100 + 100 * 0.17;\nexpected = 117;\n\
             assertEquals(expected, Price.total(100, 0.17));",
        ),
        (
            "other-arguments",
            "assertEquals(50 + 50 * 0.17, Price.total(100, 0.17));",
        ),
    ] {
        assert_eq!(reported(case, body), 0, "{case}");
    }
}

#[test]
fn other_assertion_forms_and_receivers_are_read() {
    for (case, body) in [
        (
            "variable",
            "Price price = new Price();\nassertEquals(100 + 100 * 0.17, price.total(100, 0.17));",
        ),
        (
            "described",
            "assertThat(Price.total(100, 0.17)).as(\"sum\").isEqualTo(100 + 100 * 0.17);",
        ),
        (
            "swapped",
            "assertEquals(Price.total(100, 0.17), 100 + 100 * 0.17);",
        ),
    ] {
        assert_eq!(reported(case, body), 1, "{case}");
    }
}
