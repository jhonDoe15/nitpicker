//! Detectors of single constructs and of tags that depart from SpotBugs on purpose: each shape that is no longer
//! reported is paired with a twin that still is.
mod spotbugs_run;

fn marked(source: &str, marks: &[&str]) -> Vec<u64> {
    let lines = source.lines().enumerate();
    lines
        .filter(|(_, line)| marks.iter().any(|mark| line.ends_with(mark)))
        .map(|(at, _)| at as u64 + 1)
        .collect()
}

fn check(rule: &str, source: &str) {
    check_with(rule, source, &[]);
}

fn check_with(rule: &str, source: &str, others: &[(&str, &str)]) {
    let files = [&[("e/Lab.java", source)], others].concat();
    let found = |flags: &[&str]| -> Vec<u64> {
        let rows = spotbugs_run::lines_with(rule, &files, flags);
        rows.into_iter().map(|(_, line)| line).collect()
    };
    assert_eq!(found(&[]), marked(source, &["// kept"]), "hardened");
    let exact = found(&["--spotbugs-exact"]);
    assert_eq!(exact, marked(source, &["// kept", "// exact"]), "exact");
}

#[test]
fn this_is_no_argument_of_the_method() {
    check(
        "AA_ASSERTION_OF_ARGUMENTS",
        "package e;

public class Lab {
  static boolean track(Object any) { return any != null; }
  public void opens() {
    assert track(this); // exact
  }
  public void takes(Object given) {
    assert track(given); // kept
  }
}
",
    );
}

#[test]
fn asking_whether_assertions_run_is_no_side_effect() {
    check(
        "ASE_ASSERTION_WITH_SIDE_EFFECT",
        "package e;

class Lab {
  boolean asks() {
    boolean on = false;
    assert on = true; // exact
    return on;
  }
  boolean counts(int left) {
    int seen = 0;
    assert ++seen < left; // kept
    return seen > 0;
  }
  boolean ready;
  void readies(int left) {
    assert left > 0 && (ready = true); // kept
    assert ready |= true; // kept
  }
}
",
    );
}

#[test]
fn a_method_named_after_a_longer_word_is_no_change() {
    check(
        "ASE_ASSERTION_WITH_SIDE_EFFECT_METHOD",
        "package e;

class Lab {
  Object address() { return this; }
  boolean addAll() { return true; }
  boolean settled() { return true; }
  boolean set() { return true; }
  void calls() {
    assert address() != null; // exact
    assert addAll(); // kept
    assert settled(); // exact
    assert set(); // kept
  }
}
",
    );
}

#[test]
fn a_resource_named_from_the_root_is_the_same_for_a_subclass() {
    let rooted = |name: &str, mark: &str| {
        format!(
            "package e;

public class Lab {{
  Object reads() {{
    return getClass().getResource(\"{name}\"); // {mark}
  }}
}}
"
        )
    };
    check("UI_INHERITANCE_UNSAFE_GETRESOURCE", &rooted("/a.txt", "exact"));
    check("UI_INHERITANCE_UNSAFE_GETRESOURCE", &rooted("a.txt", "kept"));
}

#[test]
fn a_rooted_resource_does_not_hide_a_later_one() {
    let source = "package e;

public class Lab {
  Object logo() { return getClass().getResource(\"/logo.png\"); }
  Object named() { return getClass().getResource(\"conf.xml\"); }
}
";
    let rule = "UI_INHERITANCE_UNSAFE_GETRESOURCE";
    let files = [("e/Lab.java", source)];
    assert_eq!(spotbugs_run::lines(rule, &files), spotbugs_run::at("Lab.java", &[5]));
    let exact = spotbugs_run::lines_with(rule, &files, &["--spotbugs-exact"]);
    assert_eq!(exact, spotbugs_run::at("Lab.java", &[4]));
}

#[test]
fn a_value_escaped_on_the_spot_is_no_xml_injection() {
    check(
        "POTENTIAL_XML_INJECTION",
        "package e;

class Lab {
  String escape(String text) { return text; }
  String cleaned(String text) {
    StringBuilder built = new StringBuilder();
    built.append(\"<a>\");
    built.append(escape(text)); // exact
    return built.toString();
  }
  String replaced(String text) {
    StringBuilder built = new StringBuilder();
    built.append(\"<a>\");
    built.append(text.replace(\"<\", \"&lt;\")); // exact
    return built.toString();
  }
  String trimmed(String text) {
    StringBuilder built = new StringBuilder();
    built.append(\"<a>\");
    built.append(text.trim()); // kept
    return built.toString();
  }
}
",
    );
}

#[test]
fn only_what_takes_every_opening_bracket_out_escapes_a_value() {
    check(
        "POTENTIAL_XML_INJECTION",
        "package e;

class Lab {
  String escapeXml(String text) { return text; }
  String unescapeXml(String text) { return text; }
  String unEscapeXml(String text) { return text; }
  String percentEncodedToRaw(String text) { return text; }
  String unescaped(String text) {
    StringBuilder built = new StringBuilder();
    built.append(\"<a>\");
    built.append(unescapeXml(text)); // kept
    return built.toString();
  }
  String reversed(String text) {
    StringBuilder built = new StringBuilder();
    built.append(\"<a>\");
    built.append(unEscapeXml(text)); // kept
    return built.toString();
  }
  String decoded(String text) {
    StringBuilder built = new StringBuilder();
    built.append(\"<a>\");
    built.append(percentEncodedToRaw(text)); // kept
    return built.toString();
  }
  String entity(String text) {
    StringBuilder built = new StringBuilder();
    built.append(\"<a>\");
    built.append(text.replace(\"&lt;\", \"<\")); // kept
    return built.toString();
  }
  String bracket(String text) {
    StringBuilder built = new StringBuilder();
    built.append(\"<a>\");
    built.append(text.replace(\"[\", \"<\")); // kept
    return built.toString();
  }
  String first(String text) {
    StringBuilder built = new StringBuilder();
    built.append(\"<a>\");
    built.append(text.replaceFirst(\"<\", \"\")); // kept
    return built.toString();
  }
  String put(String text) {
    StringBuilder built = new StringBuilder();
    built.append(\"<a>\");
    built.append(escapeXml(text).replace(\"&lt;\", \"<\")); // kept
    return built.toString();
  }
  String chained(String text) {
    StringBuilder built = new StringBuilder();
    built.append(\"<a>\");
    built.append(text.replace(\"<\", \"&lt;\").replace(\">\", \"&gt;\").trim()); // exact
    return built.toString();
  }
  String letter(String text) {
    StringBuilder built = new StringBuilder();
    built.append(\"<a>\");
    built.append(text.replace('<', ' ')); // exact
    return built.toString();
  }
  String either(String text) {
    StringBuilder built = new StringBuilder();
    built.append(\"<a>\");
    built.append(text == null ? \"\" : escapeXml(text)); // exact
    return built.toString();
  }
  String half(String text) {
    StringBuilder built = new StringBuilder();
    built.append(\"<a>\");
    built.append(text.isEmpty() ? text : escapeXml(text)); // kept
    return built.toString();
  }
  String held(String text) {
    StringBuilder built = new StringBuilder();
    String safe = escapeXml(text);
    built.append(\"<a>\");
    built.append(safe); // exact
    return built.toString();
  }
  String later(String text) {
    StringBuilder built = new StringBuilder();
    String safe = escapeXml(text);
    if (text.isEmpty()) { safe = text; }
    built.append(\"<a>\");
    built.append(safe); // kept
    return built.toString();
  }
}
",
    );
}

#[test]
fn an_origin_sent_back_after_it_was_looked_up_is_not_open() {
    check_with(
        "PERMISSIVE_CORS",
        "package e;

import java.util.Set;
import javax.servlet.http.HttpServletRequest;
import javax.servlet.http.HttpServletResponse;

class Lab {
  static final Set<String> ALLOWED = Set.of(\"https://example.org\");
  void looked(HttpServletRequest request, HttpServletResponse response) {
    String origin = request.getHeader(\"Origin\");
    if (origin != null && ALLOWED.contains(origin)) {
      response.setHeader(\"Access-Control-Allow-Origin\", origin); // exact
    }
  }
  void refused(HttpServletRequest request, HttpServletResponse response) {
    String origin = request.getHeader(\"Origin\");
    if (!ALLOWED.contains(origin)) {
      response.setHeader(\"Access-Control-Allow-Origin\", origin); // kept
    }
  }
  void otherwise(HttpServletRequest request, HttpServletResponse response) {
    String origin = request.getHeader(\"Origin\");
    if (ALLOWED.contains(origin)) {
      response.setStatus(200);
    } else {
      response.setHeader(\"Access-Control-Allow-Origin\", origin); // kept
    }
  }
  void either(HttpServletRequest request, HttpServletResponse response, boolean all) {
    String origin = request.getHeader(\"Origin\");
    if (all || ALLOWED.contains(origin)) {
      response.setHeader(\"Access-Control-Allow-Origin\", origin); // kept
    }
  }
  void part(HttpServletRequest request, HttpServletResponse response) {
    String origin = request.getHeader(\"Origin\");
    if (origin.contains(\"example.org\")) {
      response.setHeader(\"Access-Control-Allow-Origin\", origin); // kept
    }
  }
  void present(HttpServletRequest request, HttpServletResponse response) {
    String origin = request.getHeader(\"Origin\");
    if (origin != null) {
      response.setHeader(\"Access-Control-Allow-Origin\", origin); // kept
    }
  }
}
",
        &[
            (
                "javax/servlet/http/HttpServletRequest.java",
                "package javax.servlet.http; public interface HttpServletRequest { String getHeader(String name); }",
            ),
            (
                "javax/servlet/http/HttpServletResponse.java",
                "package javax.servlet.http; public interface HttpServletResponse {
  void setHeader(String name, String value); void setStatus(int code); }",
            ),
        ],
    );
}
