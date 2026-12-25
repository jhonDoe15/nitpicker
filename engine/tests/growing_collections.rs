//! Which keys and elements `UnboundedCollectionField` takes for data that arrives at run time.
mod own_java_rules;

use std::fmt::Write;
use std::time::{Duration, Instant};

const RULE: &str = "UnboundedCollectionField";
const HEAD: &str = "package shop;

import com.google.common.cache.Cache;
import com.google.common.cache.CacheBuilder;
import java.time.LocalDate;
import java.util.*;
import java.util.concurrent.*;

@jakarta.inject.Singleton
class Case {
    interface StopListener {}

    record User(String id) {
        String getId() {
            return id;
        }
    }

    static class Cleaner {
        static void clean(Map<String, String> entries) {}
    }

";

#[test]
fn a_shared_collection_that_input_fills_is_reported() {
    own_java_rules::check(RULE, HEAD, "reported", include_str!("growing_collections/reported.txt"));
}

#[test]
fn a_collection_that_code_fills_or_that_shrinks_is_not_reported() {
    own_java_rules::check(RULE, HEAD, "silent", include_str!("growing_collections/silent.txt"));
}

fn many_fields() -> String {
    (0..150).fold(String::from("## many fields\n"), |mut text, at| {
        let _ = writeln!(text, "    private final Map<String, String> M{at} = new HashMap<>(); // reported");
        let _ = writeln!(text, "    void put{at}(String userId, String value) {{ M{at}.put(userId, value); }}");
        text
    })
}

fn call_chain() -> String {
    let mut text = String::from("## a chain of calls\n    private final Map<String, String> M = new HashMap<>(); // reported\n");
    for at in 0..200 {
        let next = at + 1;
        let _ = writeln!(text, "    private void f{at}(String url) {{ f{next}(url); f{next}(url); }}");
    }
    text + "    private void f200(String url) { M.put(url, url); }\n"
}

fn many_additions() -> String {
    let mut text = String::from("## many additions\n    private final Map<String, String> M = new HashMap<>(); // reported\n");
    for at in 0..200 {
        let _ = writeln!(text, "    private void g{at}(String url) {{ M.put(url, url); }}");
        let _ = writeln!(text, "    void h{at}(String url) {{ g{at}(url); }}");
    }
    text
}

fn doubled_values() -> String {
    let mut text = String::from(
        "## a value that doubles\n    private final Map<String, String> M = new HashMap<>(); // reported\n    static void put(String url, boolean more) {\n        String key = url;\n",
    );
    for _ in 0..40 {
        text.push_str("        if (more) { key = key + key; }\n");
    }
    text + "        M.compute(key, (all, old) -> old == null ? url : old);\n    }\n"
}

#[test]
fn many_fields_long_chains_and_doubled_values_take_no_time() {
    for case in [many_fields(), call_chain(), many_additions(), doubled_values()] {
        let start = Instant::now();
        own_java_rules::check(RULE, HEAD, "speed", &case);
        assert!(start.elapsed() < Duration::from_secs(5), "{} took {:?}", case.lines().next().unwrap_or_default(), start.elapsed());
    }
}
