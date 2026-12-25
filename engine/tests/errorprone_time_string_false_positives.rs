//! Error Prone checks about times, strings and nullness, hardened against #4929, #4639, #4208, #4199, #4179, #4110 and
//! #4109: each test pairs the shapes no longer reported with the nearest ones that still are.
#[path = "support/errorprone_lines.rs"]
mod errorprone_lines;
use errorprone_lines::lines;

/// The lines of the source that carry the marker.
fn marked(source: &str) -> Vec<u64> {
    source
        .lines()
        .enumerate()
        .filter(|(_, line)| line.ends_with("// reported"))
        .map(|(at, _)| at as u64 + 1)
        .collect()
}

fn check(name: &str, path: &str, source: &str, flags: &[&str]) {
    assert_eq!(
        lines(name, &[(path, source)], flags),
        marked(source),
        "{name} {flags:?}"
    );
}

#[test]
fn a_local_date_only_stored_in_an_object_that_stays_in_the_test_is_skipped() {
    let source = r#"
import static org.junit.jupiter.api.Assertions.assertEquals;
import java.time.LocalDate;
import java.time.LocalDateTime;
import org.junit.jupiter.api.Test;

class EventTest {
  record Event(LocalDate date, String path) {}
  record Stamp(LocalDateTime at, String path) {}
  record Seen(LocalDate day, String path) {}

  @Test
  void kept() {
    Event event = new Event(LocalDate.now(), "/x");
    Stamp stamp = new Stamp(LocalDateTime.now(), "/y");
    assertEquals("/x", event.path());
    assertEquals("/y", stamp.path());
  }

  @Test
  void handedOn() {
    Event event = new Event(LocalDate.now(), "/x"); // reported
    send(event);
  }

  @Test
  void compared() {
    Event event = new Event(LocalDate.now(), "/x"); // reported
    assertEquals(event, event);
  }

  @Test
  void readBack() {
    Seen seen = new Seen(LocalDate.now(), "/x"); // reported
    assertEquals(1, seen.day().getDayOfMonth());
  }

  @Test
  void later(int which) {
    switch (which) {
      case 1:
        Stamp stamp = new Stamp(LocalDateTime.now(), "/z"); // reported
        stamp.path();
      case 2:
        take(stamp);
    }
  }

  private void take(Stamp stamp) {}

  @Test
  void passedDirectly() {
    send(new Event(LocalDate.now(), "/x")); // reported
  }

  private void send(Event event) {}
}
"#;
    check("JavaTimeDefaultTimeZone", "src/test/java/EventTest.java", source, &[]);
}

#[test]
fn default_charset_skips_every_shape_of_ascii_constant() {
    let source = r#"
class T {
  static final float F = 1.5f;

  void constants() {
    final String local = "x";
    local.getBytes();
    ((String) "a").getBytes();
    ("a" + 1.5f).getBytes();
    ("a" + F).getBytes();
  }

  void others(String given, float part) {
    String local = "x";
    local.getBytes(); // reported
    ((String) given).getBytes(); // reported
    ("a" + part).getBytes(); // reported
    final String accented = "caf\u00e9";
    accented.getBytes(); // reported
  }

  void shadowed(Object given) {
    final String text = "a";
    new Object() {
      void inner() {
        if (given instanceof String text) {
          text.getBytes(); // reported
        }
      }
    };
  }

  void parameter(String local) {
    local.getBytes(); // reported
  }
}
"#;
    check("DefaultCharset", "T.java", source, &[]);
}

#[test]
fn default_locale_skips_numeric_date_patterns_and_hex_formats() {
    let source = r#"
import java.time.format.DateTimeFormatter;
import java.util.Locale;

class T {
  static final String STAMP = "yyyy-MM-dd'T'HH:mm:ss.SSSXXX";

  void skipped(byte b, long seed) {
    DateTimeFormatter.ofPattern(STAMP);
    DateTimeFormatter.ofPattern("yyyyMMdd 'at' HHmmZ");
    String.format("%02x", b);
    String.format("%s-%08X", "a", seed);
    "%#010x".formatted(seed);
  }

  void kept(double ratio, String pattern) {
    DateTimeFormatter.ofPattern("dd MMM yyyy"); // reported
    DateTimeFormatter.ofPattern("EEE"); // reported
    DateTimeFormatter.ofPattern("hh:mm a"); // reported
    DateTimeFormatter.ofPattern("YYYY-ww"); // reported
    DateTimeFormatter.ofPattern("HH:mm z"); // reported
    DateTimeFormatter.ofPattern(pattern); // reported
    DateTimeFormatter.ofPattern("yyyy").localizedBy(Locale.FRANCE); // reported
    String.format("%d", 5); // reported
    String.format("%x %.2f", 5, ratio); // reported
    String.format("%S", "a"); // reported
  }
}
"#;
    check("DefaultLocale", "T.java", source, &[]);
}

#[test]
fn java_time_suggestions_wait_for_the_release_that_has_them() {
    let source = r#"
import java.time.Duration;

class T {
  void f(Duration backoff) throws Exception {
    Thread.sleep(250);
    java.util.concurrent.TimeUnit.SECONDS.convert(250, java.util.concurrent.TimeUnit.MILLISECONDS);
    long s = backoff.getSeconds();
  }
}
"#;
    let found = |name: &str, level: &str| lines(name, &[("T.java", source)], &["--source", level]);
    assert_eq!(found("PreferJavaTimeOverload", "8"), Vec::<u64>::new());
    assert_eq!(found("PreferJavaTimeOverload", "17"), [7]);
    assert_eq!(found("PreferJavaTimeOverload", "21"), [6, 7]);
    assert_eq!(found("JavaDurationGetSecondsToToSeconds", "8"), Vec::<u64>::new());
    assert_eq!(found("JavaDurationGetSecondsToToSeconds", "11"), [8]);
}

#[test]
fn address_selection_reads_constants() {
    let source = r#"
import java.net.InetAddress;

class T {
  private static final String BIND_HOST = "10.0.0.1";
  private static final String NAME = "example.org";

  void f() throws Exception {
    InetAddress.getByName(BIND_HOST);
    InetAddress.getByName(NAME); // reported
  }
}
"#;
    check("AddressSelection", "T.java", source, &[]);
}

#[test]
fn nullaway_knows_both_keys_of_a_partition_and_what_an_optional_filter_proved() {
    let source = r#"
package demo;

import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.stream.Collectors;
import javax.annotation.Nullable;

class T {
  static class Auth {
    @Nullable Object credentials() { return null; }
    @Nullable Object other() { return null; }
  }

  void partitions(List<String> ids, Map<Boolean, List<String>> given, boolean which) {
    Map<Boolean, List<String>> split = ids.stream().collect(Collectors.partitioningBy(String::isEmpty));
    split.get(true).size();
    ids.stream().collect(Collectors.partitioningBy(String::isEmpty)).get(false).size();
    given.get(true).size(); // reported
    Map<Boolean, List<String>> grouped = ids.stream().collect(Collectors.groupingBy(String::isEmpty));
    grouped.get(true).size(); // reported
    ids.stream().collect(Collectors.partitioningBy(String::isEmpty, Collectors.reducing(null, (a, b) -> a))).get(true).length(); // reported
    Runnable later = () -> split.get(true).size();
  }

  void optionals(Optional<Auth> auth) {
    auth.filter(a -> a.credentials() != null).map(a -> a.credentials().toString());
    auth.filter(a -> a.credentials() instanceof String).ifPresent(a -> a.credentials().toString());
    auth.filter(a -> a.credentials() != null).map(a -> a.other().toString()); // reported
    auth.filter(a -> a.credentials() == null).map(a -> a.credentials().toString()); // reported
    auth.map(a -> a.credentials().toString()); // reported
  }
}
"#;
    check("NullAway", "demo/T.java", source, &["--nullaway-packages", "demo"]);
}

#[test]
fn identifier_name_suggests_no_name_that_starts_with_a_digit() {
    let root = std::env::temp_dir().join(format!("nitpicker-ep-digit-{}", std::process::id()));
    std::fs::create_dir_all(&root).expect("dir");
    std::fs::write(
        root.join("T.java"),
        "enum T { _3Widgets, _Gadgets; void _2go() {} static class _1Thing {} }\n",
    )
    .expect("write");
    let out = root.join("out.json");
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&root)
        .args(["--rules", "_ErrorProne", "--errorprone-only", "IdentifierName", "--out"])
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let text = std::fs::read_to_string(&out).expect("report");
    let _ = std::fs::remove_dir_all(&root);
    for name in ["3Widgets", "2go", "1Thing"] {
        assert!(!text.contains(&format!("'{name}'")), "{name}: {text}");
    }
    assert_eq!(text.matches("\"IdentifierName\"").count(), 4, "{text}");
    assert!(text.contains("did you mean 'gadgets'?"), "{text}");
}
