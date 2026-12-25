//! The SARIF place of a bad comparison whose value comes from a call or a field: SpotBugs 4.9.8 names the method
//! making the comparison for an `int` compared with a `long` constant, and the called method for a signed byte or a
//! nonnegative value. The expected places are what SpotBugs 4.9.8 writes for the same source, compiled.
use std::process::Command;

const GAUGE: &str = "package dial;

public class Gauge {
    boolean huge(String t) {
        return t.length() > 3000000000L;
    }

    int count() {
        return 3;
    }

    boolean big() {
        return count() == 5000000000L;
    }

    byte level() {
        return 1;
    }

    boolean high() {
        return level() == 200;
    }

    boolean below(String t) {
        return t.charAt(0) < -1;
    }

    boolean local(int x) {
        return x > 3000000000L;
    }

    int size;
    static int total;

    boolean onField() {
        return size >= 4000000000L;
    }

    boolean onStatic() {
        return total < -3000000000L;
    }

    boolean onOther(Gauge other) {
        return other.size == 2147483648L;
    }
}
";

#[test]
fn a_call_or_field_sourced_comparison_names_the_place_spotbugs_names() {
    let dir = std::env::temp_dir().join(format!("nitpicker-spotbugs-comparison-places-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("dial")).expect("dir");
    std::fs::write(dir.join("dial").join("Gauge.java"), GAUGE).expect("write");
    let out = dir.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&dir)
        .args(["--rules", "_SpotBugs", "--spotbugs-exact", "--out"])
        .arg(&out)
        .status();
    assert!(status.expect("engine runs").success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&dir);
    let mut found: Vec<(u64, String, String)> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"].as_str().is_some_and(|rule| rule.starts_with("INT_")))
        .map(|finding| {
            let place = finding["data"]["symbol"]
                .as_str()
                .unwrap_or_default()
                .split(['|', '@'])
                .next()
                .unwrap_or_default()
                .to_string();
            (
                finding["line"].as_u64().expect("line"),
                finding["rule"].as_str().unwrap_or_default().to_string(),
                place,
            )
        })
        .collect();
    found.sort();
    let row = |line: u64, rule: &str, place: &str| (line, rule.to_string(), place.to_string());
    assert_eq!(
        found,
        vec![
            row(
                5,
                "INT_BAD_COMPARISON_WITH_INT_VALUE",
                "function:dial.Gauge.huge(String)"
            ),
            row(13, "INT_BAD_COMPARISON_WITH_INT_VALUE", "function:dial.Gauge.big()"),
            row(21, "INT_BAD_COMPARISON_WITH_SIGNED_BYTE", "function:dial.Gauge.level()"),
            row(
                25,
                "INT_BAD_COMPARISON_WITH_NONNEGATIVE_VALUE",
                "function:String.charAt(int)"
            ),
            row(
                29,
                "INT_BAD_COMPARISON_WITH_INT_VALUE",
                "variable:dial.Gauge.local(int)#x"
            ),
            row(36, "INT_BAD_COMPARISON_WITH_INT_VALUE", "function:dial.Gauge.onField()"),
            row(
                40,
                "INT_BAD_COMPARISON_WITH_INT_VALUE",
                "function:dial.Gauge.onStatic()"
            ),
            row(
                44,
                "INT_BAD_COMPARISON_WITH_INT_VALUE",
                "function:dial.Gauge.onOther(Gauge)"
            ),
        ]
    );
}
