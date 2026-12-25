//! SBSC_USE_STRINGBUFFER_CONCATENATION on a builder chain written out by hand in a loop, which the engine missed:
//! `s = new StringBuilder().append(s).append(x).toString()`, `s = new StringBuilder(s).append(x).toString()` and the
//! `StringBuffer` form. The expected lines are what SpotBugs 4.9.8 reports on the same source, compiled.
use std::process::Command;

fn lines(case: &str, source: &str) -> Vec<u64> {
    let dir = std::env::temp_dir().join(format!(
        "nitpicker-spotbugs-builder-chains-{case}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.join("j/Joiner.java");
    std::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
    std::fs::write(path, source).expect("write");
    let out = dir.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&dir)
        .args(["--rules", "_SpotBugs", "--out"])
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
        .filter(|finding| finding["rule"].as_str() == Some("SBSC_USE_STRINGBUFFER_CONCATENATION"))
        .map(|finding| finding["line"].as_u64().expect("line"))
        .collect();
    found.sort_unstable();
    found
}

const JOINER: &str = "package j;

import java.util.List;

public class Joiner {
    public String plus(List<String> words) {
        String all = \"\";
        for (String word : words) {
            all += word;
        }
        return all;
    }

    public String chained(List<String> words) {
        String all = \"\";
        for (String word : words) {
            all = new StringBuilder().append(all).append(word).toString();
        }
        return all;
    }

    public String seeded(List<String> words) {
        String all = \"\";
        for (String word : words) {
            all = new StringBuilder(all).append(word).toString();
        }
        return all;
    }

    public String seededValueOf(List<String> words) {
        String all = \"\";
        for (String word : words) {
            all = new StringBuilder(String.valueOf(all)).append(\",\").append(word).toString();
        }
        return all;
    }

    public String fresh(List<String> words) {
        String all = \"\";
        for (String word : words) {
            all = new StringBuilder().append(word).append(\";\").toString();
        }
        return all;
    }

    public String buffer(List<String> words) {
        String all = \"\";
        int i = 0;
        while (i < words.size()) {
            all = new StringBuffer().append(all).append(words.get(i)).toString();
            i++;
        }
        return all;
    }

    public String outside(List<String> words) {
        StringBuilder all = new StringBuilder();
        for (String word : words) {
            all.append(word);
        }
        return all.toString();
    }
}
";

/// Reported: 9 (`+=`), 17 (empty builder, local appended first), 25 (builder seeded with the local), 50
/// (`StringBuffer` in a `while`). Not reported: 33 (seeded with `String.valueOf` of the local), 41 (the local is not
/// appended), 58 (one builder kept outside the loop).
#[test]
fn builder_chains_written_out_in_a_loop_are_reported() {
    assert_eq!(lines("plain", JOINER), vec![9, 17, 25, 50]);
}

const FLIPPER: &str = "package j;

public class Joiner {
    String rev(String[] words) {
        String all = \"\";
        for (String w : words) {
            all = new StringBuilder(all).append(w).reverse().toString();
        }
        return all;
    }

    String revOnly(String[] words) {
        String all = \"x\";
        for (String w : words) {
            all = new StringBuilder(all).reverse().toString();
        }
        return all;
    }

    String ins(String[] words) {
        String all = \"\";
        for (String w : words) {
            all = new StringBuilder(all).insert(0, w).toString();
        }
        return all;
    }

    String revFirst(String[] words) {
        String all = \"\";
        for (String w : words) {
            all = new StringBuilder(all).reverse().append(w).toString();
        }
        return all;
    }

    String emptyRev(String[] words) {
        String all = \"\";
        for (String w : words) {
            all = new StringBuilder().append(all).append(w).reverse().toString();
        }
        return all;
    }
}
";

/// A `reverse()` before or after the appends keeps the chain a concatenation in a loop (7, 31, 39); a chain that only
/// reverses (15) or inserts (23) appends nothing and is not reported, as in SpotBugs 4.9.8.
#[test]
fn builder_chains_with_reverse_in_a_loop_are_reported() {
    assert_eq!(lines("reverse", FLIPPER), vec![7, 31, 39]);
}
