//! UC_USELESS_OBJECT on objects of classes of the run, which the engine missed: an object made in a branch of a
//! lambda and only changed, one changed and then replaced by a fresh object on return, one changed by a method
//! that only counts, and one changed by a store into its field. The expected lines are what SpotBugs 4.9.8 reports
//! on the same source, compiled; the objects that escape, have a constructor or a method with a side effect, or are
//! only read are not reported by it and must not be by the engine.
use std::process::Command;

fn lines(rule: &str, file: &str, source: &str) -> Vec<u64> {
    let case = file.replace('/', "-");
    let dir = std::env::temp_dir().join(format!(
        "nitpicker-spotbugs-useless-objects-{case}-{}",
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

const BASKET: &str = "package b;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;

public class Basket {
    static int opened;

    static class Crate {
        final List<String> items = new ArrayList<>();
        String label;
        int ticks;

        void setLabel(String label) {
            this.label = label;
        }

        void tick() {
            ticks++;
        }

        void record() {
            opened++;
        }

        String label() {
            return label;
        }
    }

    static class Loud {
        String label;

        Loud() {
            System.out.println(\"loud\");
        }

        void setLabel(String label) {
            this.label = label;
        }
    }

    static class Chatty {
        String label;

        void setLabel(String label) {
            System.out.println(label);
            this.label = label;
        }
    }

    static void sortInto(List<String> words, Map<Integer, Crate> crates) {
        words.forEach(word -> {
            if (crates.containsKey(word.length())) {
                crates.get(word.length()).items.add(word);
            } else {
                Crate crate = new Crate();
                crate.items.add(word);
            }
        });
    }

    static void sortIntoKept(List<String> words, Map<Integer, Crate> crates) {
        words.forEach(word -> {
            Crate crate = new Crate();
            crate.items.add(word);
            crates.put(word.length(), crate);
        });
    }

    static Crate labelled(String name) {
        Crate crate = new Crate();
        crate.setLabel(name);
        return new Crate();
    }

    static Crate labelledKept(String name) {
        Crate crate = new Crate();
        crate.setLabel(name);
        return crate;
    }

    static void ticked(List<String> words) {
        for (String word : words) {
            Crate crate = new Crate();
            crate.tick();
        }
    }

    static void stored(String name) {
        Crate crate = new Crate();
        crate.label = name;
    }

    static void recorded() {
        Crate crate = new Crate();
        crate.record();
    }

    static String read() {
        Crate crate = new Crate();
        crate.label();
        return \"\";
    }

    static void loud(String name) {
        Loud loud = new Loud();
        loud.setLabel(name);
    }

    static void chatty(String name) {
        Chatty chatty = new Chatty();
        chatty.setLabel(name);
    }

    static void seen(List<String> words) {
        words.forEach(word -> {
            List<String> seen = new ArrayList<>();
            seen.add(word);
        });
    }
}
";

/// Reported: 58 (made in the else branch of a lambda), 73 (changed, then a fresh one returned), 86 (counted up in a
/// loop), 92 (a field stored into), 119 (a list in a lambda). Not reported: 66 (put into a map), 79 (returned),
/// 97 (the method writes a static field), 102 (only read), 108 (the constructor prints), 113 (the setter prints).
#[test]
fn objects_of_the_run_only_changed_are_useless() {
    assert_eq!(
        lines("UC_USELESS_OBJECT", "b/Basket.java", BASKET),
        vec![58, 73, 86, 92, 119]
    );
}

const STALL: &str = "package b;

import java.util.ArrayList;
import java.util.List;

class Tally {
    int n;

    void bump(int k) {
        n = k;
    }
}

public class Stall {
    static Tally make() {
        return new Tally();
    }

    Tally fresh() {
        Tally t = new Tally();
        t.bump(3);
        t = new Tally();
        return t;
    }

    Tally kept() {
        Tally t = new Tally();
        t.bump(3);
        return t;
    }

    List<String> listed() {
        List<String> l = new ArrayList<>();
        l.add(\"a\");
        l = new ArrayList<>();
        return l;
    }

    Tally branchy(boolean f) {
        Tally t = new Tally();
        t.bump(3);
        if (f) {
            t = new Tally();
        }
        return t;
    }

    Tally viaCall() {
        Tally t = new Tally();
        t.bump(3);
        t = make();
        return t;
    }

    Tally readsFirst() {
        Tally t = new Tally();
        t.bump(3);
        System.out.println(t.n);
        t = new Tally();
        return t;
    }
}
";

/// A local changed and then given a fresh value in the same block holds a useless first object, as SpotBugs 4.9.8
/// reports: 20 (a fresh object of the run), 33 (a fresh list), 49 (the result of a call). Not reported: 26 (kept and
/// returned), 40 (replaced only in a branch), 56 (read before it is replaced).
#[test]
fn an_object_only_changed_before_the_local_is_given_a_fresh_one_is_useless() {
    assert_eq!(lines("UC_USELESS_OBJECT", "b/Stall.java", STALL), vec![20, 33, 49]);
}

const LATER: &str = "package pond;

import java.util.ArrayList;
import java.util.List;

public class Later {
    static class Counter {
        int n;

        void bump() {
            n++;
        }

        static Counter load() {
            return new Counter();
        }
    }

    Counter declaredLater() {
        Counter c;
        c = new Counter();
        c.bump();
        c = Counter.load();
        return c;
    }

    void listLater() {
        List<String> names;
        names = new ArrayList<>();
        names.add(\"a\");
    }

    void branchLater(boolean b) {
        List<String> names;
        if (b) {
            names = new ArrayList<>();
            names.add(\"a\");
        }
    }

    Counter keptLater() {
        Counter c;
        c = new Counter();
        c.bump();
        return c;
    }

    List<String> listKept() {
        List<String> names;
        names = new ArrayList<>();
        names.add(\"a\");
        return names;
    }
}
";

/// A local declared without a value and given a new object by its first store is followed from there, as SpotBugs
/// 4.9.8 does: 21 (changed, then replaced by a call's result), 29 (a list only added to), 36 (the store in a branch).
/// Not reported: 44 and 51 (kept and returned).
#[test]
fn an_object_stored_into_a_local_declared_without_a_value_is_followed() {
    assert_eq!(lines("UC_USELESS_OBJECT", "pond/Later.java", LATER), vec![21, 29, 36]);
}
