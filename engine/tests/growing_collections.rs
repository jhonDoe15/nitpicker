//! Which keys and elements `UnboundedCollectionField` takes for data that keeps changing.
mod own_java_rules;

use std::fmt::Write;
use std::time::{Duration, Instant};

const RULE: &str = "UnboundedCollectionField";
const HEAD: &str = "package shop;

import com.google.common.cache.Cache;
import com.google.common.cache.CacheBuilder;
import java.time.LocalDate;
import java.time.LocalDateTime;
import java.util.*;
import java.util.concurrent.*;
import java.util.concurrent.atomic.AtomicLong;
import javax.servlet.http.HttpServletRequest;
import javax.servlet.http.HttpSession;
import org.springframework.beans.factory.annotation.Autowired;
import org.springframework.scheduling.annotation.Scheduled;
import org.springframework.web.bind.annotation.*;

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

const FIELD: &str = "    private final Map<String, String> M = new HashMap<>(); // reported\n";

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
        let _ = writeln!(
            text,
            "    private final Map<String, String> M{at} = new HashMap<>(); // reported"
        );
        let _ = writeln!(
            text,
            "    void put{at}(String value) {{ M{at}.put(UUID.randomUUID().toString(), value); }}"
        );
        text
    })
}

fn call_chain() -> String {
    let mut text = String::from("## a chain of calls\n    private final Map<String, String> M = new HashMap<>();\n");
    for at in 0..200 {
        let next = at + 1;
        let _ = writeln!(
            text,
            "    private void f{at}(String url) {{ f{next}(url); f{next}(url); }}"
        );
    }
    text + "    private void f200(String url) { M.put(url, url); }\n"
}

fn many_additions() -> String {
    let mut text = format!("## many additions\n{FIELD}");
    for at in 0..200 {
        let _ = writeln!(text, "    private void g{at}(String url) {{ M.put(url, url); }}");
        let _ = writeln!(text, "    void h{at}() {{ g{at}(UUID.randomUUID().toString()); }}");
    }
    text
}

fn doubled_values() -> String {
    let mut text = format!(
        "## a value that doubles\n{FIELD}    void put(String url, boolean more) {{\n        String key = UUID.randomUUID().toString();\n"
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
        let name = case.lines().next().unwrap_or_default();
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "{name} took {:?}",
            start.elapsed()
        );
    }
}
