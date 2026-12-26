//! GoogleNonConstantFieldName on the columns of a hand-written jOOQ table (#4100): UPPER_CASE instance `TableField`s are
//! not reported; other fields, and `TableField`s outside a table, are.
use std::process::Command;

const TABLE: &str = "package e;

import org.jooq.TableField;
import org.jooq.impl.TableImpl;

class OrdersTable extends TableImpl<Record> {
  public final TableField<Record, Long> ORDER_ID = null;
  public final TableField<Record, String> STATE = null;
  public final String LABEL = null;
  public final TableField<Record, Long> Order_Id = null;
}
";

const HOLDER: &str = "package e;

import org.jooq.TableField;

class Columns {
  public final TableField<Record, Long> ORDER_ID = null;
}
";

fn lines(name: &str, source: &str) -> Vec<u64> {
    let dir = std::env::temp_dir().join(format!("nitpicker-jooq-columns-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("e")).expect("dir");
    std::fs::write(dir.join("e").join(name), source).expect("write");
    let out = dir.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&dir)
        .args(["--rules", "Checkstyle", "--out"])
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&dir);
    let mut found: Vec<u64> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| {
            finding["rule"]
                .as_str()
                .is_some_and(|rule| rule.contains("GoogleNonConstantFieldName"))
        })
        .filter_map(|finding| finding["line"].as_u64())
        .collect();
    found.sort_unstable();
    found
}

#[test]
fn jooq_table_columns_are_left_out() {
    assert_eq!(lines("OrdersTable.java", TABLE), [9, 10]);
    assert_eq!(lines("Columns.java", HOLDER), [6]);
}
