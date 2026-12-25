//! SE_COMPARATOR_SHOULD_BE_SERIALIZABLE and RR_NOT_CHECKED where the engine used to report more than SpotBugs 4.9.8:
//! an inner comparator that keeps its outer instance, and a read into a buffer as long as the stream says it holds
//! (priority 3 in SpotBugs, so only with `--spotbugs-low-priority`). The expected lines are what SpotBugs 4.9.8
//! reports on the same sources, compiled.
use std::process::Command;

fn lines(rule: &str, case: &str, file: &str, source: &str, flags: &[&str]) -> Vec<u64> {
    let dir = std::env::temp_dir().join(format!(
        "nitpicker-spotbugs-comparators-reads-{case}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.join(file);
    std::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
    std::fs::write(path, source).expect("write");
    let out = dir.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&dir)
        .args(["--rules", "_SpotBugs", "--out"])
        .arg(&out)
        .args(flags)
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

    class HeavierFirst implements Comparator<String> {
        public int compare(String a, String b) {
            return weight(a) - weight(b);
        }
    }

    class Detached implements Comparator<String> {
        public int compare(String a, String b) {
            return a.compareTo(b);
        }
    }

    static class Backwards implements Comparator<String> {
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
        copy.sort(new HeavierFirst());
        return copy;
    }
}
";

#[test]
fn an_inner_comparator_that_keeps_its_outer_instance_is_not_reported() {
    assert_eq!(
        lines(
            "SE_COMPARATOR_SHOULD_BE_SERIALIZABLE",
            "comparators",
            "c/Ranker.java",
            RANKER,
            &[]
        ),
        vec![18, 24]
    );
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

    public static void lengthArgument(InputStream in, int n) throws IOException {
        byte[] data = new byte[n];
        in.read(data, 0, in.available());
    }

    public static void lengthLocal(InputStream in) throws IOException {
        byte[] data = new byte[16];
        int k = in.available();
        in.read(data, 0, k);
    }

    public static void askedEarlier(InputStream in) throws IOException {
        int k = in.available();
        System.out.println(k);
        in.read(new byte[16]);
    }

    public static void askedInAnotherBranch(InputStream in, boolean peek) throws IOException {
        if (peek) {
            System.out.println(in.available());
        } else {
            in.read(new byte[16]);
        }
    }

    public static void askedAfter(InputStream in) throws IOException {
        in.read(new byte[16]);
        System.out.println(in.available());
    }

    public static void lengthOfTheBuffer(InputStream in) throws IOException {
        byte[] data = new byte[16];
        in.read(data, 0, data.length);
    }
}
";

/// A read in a method that asked `available()` or `File.length()` before it is priority 3, whether the answer sizes
/// the buffer, gives the length argument or is not used by the read at all; asked only after the read, it stays 2.
#[test]
fn a_read_into_a_buffer_as_long_as_the_stream_says_is_low_priority() {
    assert_eq!(
        lines("RR_NOT_CHECKED", "reads", "s/Reader.java", READER, &[]),
        vec![26, 32, 38, 68, 74]
    );
    let low = lines(
        "RR_NOT_CHECKED",
        "reads-low",
        "s/Reader.java",
        READER,
        &["--spotbugs-low-priority"],
    );
    assert_eq!(low, vec![12, 19, 26, 32, 38, 44, 50, 56, 63, 68, 74]);
}

const TAPS: &str = "package creek;

import java.io.IOException;
import java.io.InputStream;
import java.util.function.IntSupplier;

public class Taps {
    void lambdaFirst(InputStream in) throws IOException {
        byte[] buf = new byte[64];
        IntSupplier probe = () -> {
            try {
                return in.available();
            } catch (IOException e) {
                return 0;
            }
        };
        in.read(buf, 0, buf.length);
        System.out.println(probe.getAsInt());
    }

    void innerFirst(InputStream in) throws IOException {
        byte[] buf = new byte[64];
        Object shown = new Object() {
            @Override
            public String toString() {
                try {
                    return \"left \" + in.available();
                } catch (IOException e) {
                    return \"none\";
                }
            }
        };
        in.read(buf);
        System.out.println(shown);
    }

    void plainFirst(InputStream in) throws IOException {
        byte[] buf = new byte[64];
        System.out.println(in.available());
        in.read(buf);
    }

    void insideLambda(InputStream in) {
        Runnable step = () -> {
            try {
                byte[] buf = new byte[in.available()];
                in.read(buf);
            } catch (IOException e) {
                throw new IllegalStateException(e);
            }
        };
        step.run();
    }
}
";

/// `available()` asked in a lambda or an anonymous class before the read is asked by another method of the class
/// file, so SpotBugs 4.9.8 keeps the read at priority 2; asked in the method itself, or in the lambda that reads, it
/// is 3.
#[test]
fn available_asked_by_a_lambda_or_an_inner_class_leaves_the_read_at_normal_priority() {
    assert_eq!(
        lines("RR_NOT_CHECKED", "taps", "creek/Taps.java", TAPS, &[]),
        vec![17, 33]
    );
    let low = lines(
        "RR_NOT_CHECKED",
        "taps-low",
        "creek/Taps.java",
        TAPS,
        &["--spotbugs-low-priority"],
    );
    assert_eq!(low, vec![17, 33, 40, 47]);
}

const LOOPS: &str = "package drift;

import java.io.IOException;
import java.io.InputStream;

public class Loops {
    void askInUpdate(InputStream in, byte[] buf) throws IOException {
        for (int i = 0; i < 3; i += in.available()) {
            in.read(buf);
        }
    }

    void readInUpdate(InputStream in, byte[] buf) throws IOException {
        for (int i = 0; i < 3; in.read(buf)) {
            i += in.available();
        }
    }

    void askInBody(InputStream in, byte[] buf) throws IOException {
        for (int i = 0; i < 3; i++) {
            in.available();
            in.read(buf);
        }
    }
}
";

/// javac puts a `for` loop's update clauses after its body, and SpotBugs 4.9.8 orders by the class file:
/// `available()` in the update comes after a read in the body (9, priority 2), and in the body before a read in the
/// update (14, priority 3), as in the body before a read there (22, priority 3).
#[test]
fn available_asked_in_a_for_update_counts_in_compiled_order() {
    assert_eq!(
        lines("RR_NOT_CHECKED", "loops", "drift/Loops.java", LOOPS, &[]),
        vec![9]
    );
    assert_eq!(
        lines(
            "RR_NOT_CHECKED",
            "loops-low",
            "drift/Loops.java",
            LOOPS,
            &["--spotbugs-low-priority"]
        ),
        vec![9, 14, 22]
    );
}
