//! SE_COMPARATOR_SHOULD_BE_SERIALIZABLE and RR_NOT_CHECKED where the engine used to report more than SpotBugs 4.9.8:
//! an inner comparator that keeps its outer instance, and a read into a buffer as long as the stream says it holds
//! (priority 3 in SpotBugs, so only with `--spotbugs-low-priority`). The expected lines are what SpotBugs 4.9.8
//! reports on the same sources, compiled.
use std::process::Command;

fn lines(rule: &str, case: &str, file: &str, source: &str, flags: &[&str]) -> Vec<u64> {
    let dir = std::env::temp_dir().join(format!("nitpicker-spotbugs-comparators-reads-{case}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.join(file);
    std::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
    std::fs::write(path, source).expect("write");
    let out = dir.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine")).arg(&dir).args(["--rules", "_SpotBugs", "--out"]).arg(&out).args(flags).status().expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&dir);
    let mut found: Vec<u64> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"].as_str() == Some(rule))
        .map(|finding| finding["line"].as_u64().expect("line"))
        .collect();
    found.sort_unstable();
    found
}

const RANKER: &str = "package c;

import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;

public class Ranker {
    private int weight(String s) {
        return s.length();
    }

    class ByWeight implements Comparator<String> {
        public int compare(String a, String b) {
            return weight(a) - weight(b);
        }
    }

    class Detached implements Comparator<String> {
        public int compare(String a, String b) {
            return a.compareTo(b);
        }
    }

    static class ByOrder implements Comparator<String> {
        public int compare(String a, String b) {
            return b.compareTo(a);
        }
    }

    List<String> sort(List<String> names) {
        List<String> copy = new ArrayList<>(names);
        copy.sort(new Comparator<String>() {
            public int compare(String a, String b) {
                return a.compareTo(b);
            }
        });
        copy.sort((a, b) -> b.compareTo(a));
        copy.sort(new ByWeight());
        return copy;
    }
}
";

#[test]
fn an_inner_comparator_that_keeps_its_outer_instance_is_not_reported() {
    assert_eq!(lines("SE_COMPARATOR_SHOULD_BE_SERIALIZABLE", "comparators", "c/Ranker.java", RANKER, &[]), vec![18, 24]);
}

const READER: &str = "package s;

import java.io.File;
import java.io.FileInputStream;
import java.io.IOException;
import java.io.InputStream;

public class Reader {
    public static byte[] available(InputStream in) throws IOException {
        int n = in.available();
        byte[] data = new byte[n];
        in.read(data);
        return data;
    }

    public static byte[] fileLength(File file) throws IOException {
        try (FileInputStream in = new FileInputStream(file)) {
            byte[] data = new byte[(int) file.length()];
            in.read(data);
            return data;
        }
    }

    public static byte[] constant(InputStream in) throws IOException {
        byte[] data = new byte[64];
        in.read(data);
        return data;
    }

    public static byte[] sized(InputStream in, int size) throws IOException {
        byte[] data = new byte[size];
        in.read(data);
        return data;
    }

    public static byte[] text(InputStream in, String text) throws IOException {
        byte[] data = new byte[text.length()];
        in.read(data);
        return data;
    }
}
";

#[test]
fn a_read_into_a_buffer_as_long_as_the_stream_says_is_low_priority() {
    assert_eq!(lines("RR_NOT_CHECKED", "reads", "s/Reader.java", READER, &[]), vec![26, 32, 38]);
    assert_eq!(lines("RR_NOT_CHECKED", "reads-low", "s/Reader.java", READER, &["--spotbugs-low-priority"]), vec![12, 19, 26, 32, 38]);
}
