//! False positives of the resource, stream and data-flow detectors (#4281, #4280, #4605, #4255, #4190, #4171, #4106,
//! #4166, #4079, #4080): each case pairs the shape that is not reported with a twin that still is.
use std::process::Command;

fn findings(source: &str, flags: &[&str]) -> Vec<(String, u64, u64)> {
    static RUNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let run = RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "nitpicker-spotbugs-resource-false-positives-{run}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    std::fs::write(dir.join("T.java"), source).expect("write");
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
    report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|finding| {
            let rule = finding["rule"].as_str().unwrap_or_default().to_string();
            (
                rule,
                finding["line"].as_u64().expect("line"),
                finding["data"]["priority"].as_u64().unwrap_or(0),
            )
        })
        .collect()
}

/// The lines a rule is reported on, in order.
fn lines(rule: &str, source: &str, flags: &[&str]) -> Vec<u64> {
    let mut found: Vec<u64> = findings(source, flags)
        .into_iter()
        .filter(|(name, ..)| name == rule)
        .map(|(_, line, _)| line)
        .collect();
    found.sort_unstable();
    found
}

const DATABASE: &str = "package e;
import java.sql.*;
import javax.sql.DataSource;
class T {
  DataSource pool;
  void closedInFinally() throws SQLException {
    Connection conn = null;
    try {
      conn = pool.getConnection();
      conn.commit();
    } finally {
      closeQuietly(conn);
    }
  }
  static void closeQuietly(AutoCloseable c) { try { if (c != null) c.close(); } catch (Exception e) { } }
  Connection handedOut() throws SQLException {
    Connection c = pool.getConnection();
    c.setAutoCommit(false);
    return c;
  }
  void dropped() throws SQLException {
    Connection c = pool.getConnection();
    c.commit();
  }
}
";

#[test]
fn a_connection_closed_in_finally_or_returned_is_not_left_open() {
    assert_eq!(lines("ODR_OPEN_DATABASE_RESOURCE", DATABASE, &[]), [22]);
}

const STREAMS: &str = "package e;
import java.io.*;
class Base { final InputStream in; Base(InputStream in) { this.in = in; } }
class T extends Base {
  T(File file) throws IOException { super(new BufferedInputStream(new FileInputStream(file))); }
  T(String name) throws IOException { this(new File(name)); InputStream left = new FileInputStream(name); left.read(); }
  T(int fd) throws IOException { this(new FileInputStream(\"a\")); }
  T(InputStream in) { super(in); }
  void read(File file) throws IOException { InputStream in = new FileInputStream(file); in.read(); }
}
";

#[test]
fn a_stream_handed_to_the_superclass_constructor_is_not_left_open() {
    assert_eq!(lines("OS_OPEN_STREAM", STREAMS, &[]), [6, 9]);
    assert_eq!(lines("OS_OPEN_STREAM", STREAMS, &["--spotbugs-exact"]), [5, 6, 7, 9]);
}

const LOMBOK: &str = "package e;
import java.io.*;
import lombok.Cleanup;
import lombok.Synchronized;
class T {
  void cleaned(InputStream in) throws IOException { @Cleanup InputStream s = in; }
  void plain(InputStream in) throws IOException { InputStream s = in; }
  @Synchronized void locked() { }
  void bare() { }
  @Synchronized void busy() { System.gc(); }
}
";

#[test]
fn lombok_cleanup_and_synchronized_are_read_as_they_compile() {
    assert_eq!(lines("DLS_DEAD_LOCAL_STORE", LOMBOK, &["--lombok"]), [7]);
    assert_eq!(lines("UC_USELESS_VOID_METHOD", LOMBOK, &["--lombok"]), [8]);
}

const NEWLINES: &str = "package e;
import java.io.*;
import java.nio.file.*;
class T {
  void generated(Writer out, String name) throws IOException { out.write(String.format(\"export %s;\\n\", name)); }
  void written(Path path, String v) throws IOException { Files.writeString(path, String.format(\"a=%s\\n\", v)); }
  void bytes(Path path, String v) throws IOException { Files.write(path, String.format(\"a=%s\\n\", v).getBytes()); }
  void console(String v) { System.out.print(String.format(\"a=%s\\n\", v)); }
  void response(PrintWriter out, String v) { out.write(String.format(\"a=%s\\n\", v)); }
  String kept(String v) { return String.format(\"a=%s\\n\", v); }
  void printed(String v) { System.out.printf(\"a=%s\\n\", v); }
  void wrapped(String v) throws IOException { Writer w = new OutputStreamWriter(System.out); w.write(String.format(\"a=%s\\n\", v)); }
  void home(String v) throws IOException { new FileWriter(System.getProperty(\"user.home\")).write(String.format(\"a=%s\\n\", v)); }
}
";

#[test]
fn a_newline_written_to_a_file_is_not_reported() {
    assert_eq!(
        lines("VA_FORMAT_STRING_USES_NEWLINE", NEWLINES, &[]),
        [8, 9, 10, 11, 12]
    );
}

const PATTERNS: &str = "package e;
class T {
  record Pair(String left, String right) {}
  void checked(Object o) {
    if (o instanceof Pair(var left, var right) && left != null) { System.out.println(left); }
  }
  int switched(Object o) {
    return switch (o) { case Pair(var left, var right) -> left.length(); default -> 0; };
  }
  void overwritten(Object o) {
    if (o instanceof Pair(var left, var right)) { System.out.println(left); left = right; }
  }
}
";

#[test]
fn a_record_pattern_binding_is_not_a_dead_store() {
    assert_eq!(lines("DLS_DEAD_LOCAL_STORE", PATTERNS, &[]), [11]);
}

const CHAINS: &str = "package e;
class T {
  record Msg(boolean hasFreshKey, Long freshKey) {} record Dice(boolean six) { public boolean six() { return Math.random() > 0.8; } }
  interface Live { boolean ready(); }
  void repeated(Long key, Msg msg) {
    if (key == null && msg.hasFreshKey()) { use(1); }
    else if (key == null && !msg.hasFreshKey()) { use(2); }
    else { use(key.longValue()); }
  }
  void asWritten(Long key, Msg msg) {
    if (key == null && msg.hasFreshKey()) { use(1); }
    else if (key == null) { use(2); }
    else { use(key.longValue()); }
  }
  void impure(Long key, Live live) {
    if (key == null && live.ready()) { use(1); }
    else if (key == null && !live.ready()) { use(2); }
    else { use(key.longValue()); }
  }
  void changed(Long key, Msg msg, Msg other) {
    if (key == null && msg.hasFreshKey()) { use(1); }
    else if (key == null && !other.hasFreshKey()) { use(2); }
    else { use(key.longValue()); }
  }
  void rolled(Long key, Dice dice) {
    if (key == null && dice.six()) { use(1); }
    else if (key == null && !dice.six()) { use(2); }
    else { use(key.longValue()); }
  }
  void use(long value) {}
}
";

const GIVEN: &str = "package e;
import javax.annotation.Nonnull;
class T {
  void render(Site site, Site other, boolean flag) {
    String title = site.title();
    label(site);
    passes(site);
    if (other.title().isEmpty()) return;
    either(site);
    either(new Site());
    sometimes(site);
    sometimes(other = null);
    if (flag && site.title() != null) unsure(maybe());
    skipped(flag ? site : null);
  }
  void loose(Site site, boolean flag) {
    if (flag && site.title() != null) use(title);
    guarded(site);
  }
  String title;
  private String label(Site site) {
    if (site != null && site.title() == null) return title;
    return site.title();
  }
  private void passes(Site site) {
    if (site == null) use(title);
    read(site);
  }
  private String either(Site site) {
    if (site != null && site.title() == null) return title;
    return site.title();
  }
  private String sometimes(Site site) {
    if (site != null && site.title() == null) return title;
    return site.title();
  }
  private String unsure(Site site) {
    if (site != null && site.title() == null) return title;
    return site.title();
  }
  private String skipped(Site site) {
    if (site != null && site.title() == null) return title;
    return site.title();
  }
  private String guarded(Site site) {
    if (site != null && site.title() == null) return title;
    return site.title();
  }
  private String uncalled(Site site) {
    if (site != null && site.title() == null) return title;
    return site.title();
  }
  String open(Site site) {
    if (site != null && site.title() == null) return title;
    return site.title();
  }
  String afterSave(@Nonnull Site after) {
    if (after != null && after.title() == null) return title;
    return after.title();
  }
  Site maybe() { return null; }
  private static void read(Site site) { site.title(); }
  static void use(String text) {}
}
class Site { String title() { return \"\"; } }
";

const HANDED: &str = "package e;
import java.util.function.Function;
class T {
  static final String TITLE = null;
  void quiet(Site site) {
    if (site.title() != null) condition(site);
    literal(\"\");
    itself(this);
  }
  void loud(Site site, Site other, Site third) {
    site.count();
    int number = other.COUNT;
    byStaticCall(site);
    byStaticField(other);
    Runnable later = () -> third.title();
    inLambda(third);
    referenced(new Site());
    Function<Site, String> reference = this::referenced;
    called(new Site());
    changed(new Site());
  }
  private String condition(Site site) {
    if (site != null && site.title() == null) return TITLE;
    return site.title();
  }
  private String literal(String text) {
    if (text != null && text.isEmpty()) return TITLE;
    return text.trim();
  }
  private String itself(T owner) {
    if (owner != null && owner.hashCode() == 0) return TITLE;
    return owner.toString();
  }
  private String byStaticCall(Site site) {
    if (site != null && site.title() == null) return TITLE;
    return site.title();
  }
  private String byStaticField(Site site) {
    if (site != null && site.title() == null) return TITLE;
    return site.title();
  }
  private String inLambda(Site site) {
    if (site != null && site.title() == null) return TITLE;
    return site.title();
  }
  private String referenced(Site site) {
    if (site != null && site.title() == null) return TITLE;
    return site.title();
  }
  @Hook private String called(Site site) {
    if (site != null && site.title() == null) return TITLE;
    return site.title();
  }
  private String changed(Site site) {
    if (site.title() == null) site = Site.none();
    if (site != null && site.title() == null) return TITLE;
    return site.title();
  }
}
@interface Hook {}
class Site {
  static int COUNT;
  static void count() {}
  static Site none() { return null; }
  String title() { return \"\"; }
}
";

#[test]
fn a_parameter_a_caller_may_hand_null_to_is_still_reported() {
    let all = lines("NP_NULL_ON_SOME_PATH", HANDED, &["--spotbugs-exact"]);
    assert_eq!(all, [24, 28, 32, 36, 40, 44, 48, 52, 57]);
    assert_eq!(lines("NP_NULL_ON_SOME_PATH", HANDED, &[]), [36, 40, 44, 48, 52, 57]);
}

#[test]
fn a_null_test_of_a_parameter_no_caller_hands_null_to_is_not_reported() {
    let some = lines("NP_NULL_ON_SOME_PATH", GIVEN, &[]);
    let exact = lines("NP_NULL_ON_SOME_PATH", GIVEN, &["--spotbugs-exact"]);
    assert_eq!(
        (some, exact),
        (vec![35, 39, 43, 47, 51, 55], vec![23, 31, 35, 39, 43, 47, 51, 55, 59])
    );
    assert_eq!(lines("NP_NULL_PARAM_DEREF", GIVEN, &[]), [0; 0]);
    assert_eq!(lines("NP_NULL_PARAM_DEREF", GIVEN, &["--spotbugs-exact"]), [27]);
}

#[test]
fn a_null_path_an_else_if_chain_rules_out_is_not_reported() {
    assert_eq!(lines("NP_NULL_ON_SOME_PATH", CHAINS, &[]), [18, 23, 28]);
}

const SENTINEL: &str = "package e;
import java.util.List;
class T {
  int longest(List<List<String>> all) {
    int best = -1;
    for (List<String> list : all) { int count = list.size(); if (count > best) best = count; }
    return best;
  }
  boolean negative(List<String> list) { return list.size() < -1; }
}
";

#[test]
fn a_maximum_that_starts_at_a_negative_sentinel_is_not_a_bad_comparison() {
    assert_eq!(lines("INT_BAD_COMPARISON_WITH_NONNEGATIVE_VALUE", SENTINEL, &[]), [9]);
}

const BOOLEANS: &str = "package e;
class T {
  /** @return null when the input is blank, meaning \"leave unchanged\" */
  Boolean documented(String s) { if (s.isBlank()) return null; return true; }
  @org.jspecify.annotations.Nullable Boolean annotated(String s) { if (s.isBlank()) return null; return true; }
  /** @return the flag, never {@code null} */
  Boolean denied(String s) { if (s.isBlank()) return null; return true; }
  /** @return true if the input is null */
  Boolean aboutInput(String s) { if (s.isBlank()) return null; return true; }
  Boolean silent(String s) { if (s.isBlank()) return null; return true; }
  /** @return the flag or {@code null} */
  Boolean tested(String s) { if (s.isBlank()) return null; return true; }
  /** @return null when unknown */
  Boolean assigned(String s) { if (s.isBlank()) return null; return true; }
  /** @return null when unknown */
  Boolean passed(String s) { if (s.isBlank()) return null; return true; }
  /** @return null when unknown */
  Boolean unwrapped(String s) { if (s.isBlank()) return null; return true; }
  void take(boolean flag) {}
  void use(String s, boolean b) {
    if (tested(s)) { Boolean held = documented(s); documented(s); }
    b = assigned(s);
    take(passed(s));
    unwrapped(s).booleanValue();
  }
}
";

#[test]
fn a_documented_tri_state_boolean_is_reported_at_low_priority() {
    let mut found: Vec<(u64, u64)> = findings(BOOLEANS, &[])
        .into_iter()
        .filter(|(rule, ..)| rule == "NP_BOOLEAN_RETURN_NULL")
        .map(|(_, line, priority)| (line, priority))
        .collect();
    found.sort_unstable();
    assert_eq!(
        found,
        [
            (4, 3),
            (5, 3),
            (7, 2),
            (9, 2),
            (10, 2),
            (12, 2),
            (14, 2),
            (16, 2),
            (18, 2)
        ]
    );
}

const HELPERS: &str = "package e;
import java.sql.*;
import javax.sql.DataSource;
class T {
  DataSource pool;
  void closedByHelper() throws SQLException {
    Connection conn = null;
    Statement st = null;
    try {
      conn = pool.getConnection();
      st = conn.createStatement();
      st.execute(\"x\");
    } finally {
      close(st);
      close(conn);
    }
  }
  void onlyLooked() throws SQLException {
    Connection conn = pool.getConnection();
    try {
      Statement st = conn.createStatement();
      look(st);
    } finally {
      close(conn);
    }
  }
  void closedSometimes() throws SQLException {
    Connection conn = pool.getConnection();
    try {
      Statement st = conn.createStatement();
      maybe(st, false);
    } finally {
      close(conn);
    }
  }
  void closedOnlyIfNull() throws SQLException {
    Connection conn = pool.getConnection();
    try {
      Statement st = conn.createStatement();
      inverted(st);
    } finally {
      close(conn);
    }
  }
  void closedUnlessSkipped() throws SQLException {
    Connection conn = pool.getConnection();
    try {
      Statement st = conn.createStatement();
      skipping(st, true);
    } finally {
      close(conn);
    }
  }
  static void close(AutoCloseable c) { try { if (c != null) c.close(); } catch (Exception e) { } }
  static void inverted(AutoCloseable c) throws SQLException { try { if (c == null) c.close(); } catch (Exception e) { } }
  static void skipping(AutoCloseable c, boolean skip) { if (skip) return; try { c.close(); } catch (Exception e) { } }
  static void look(AutoCloseable c) { }
  static void maybe(AutoCloseable c, boolean now) { try { if (now) c.close(); } catch (Exception e) { } }
}
";

/// A static helper of the file that closes the `AutoCloseable` it is given settles the obligation (#5084), which
/// SpotBugs does not follow. Still reported: a helper that does not close it, or may leave before it does.
#[test]
fn a_statement_closed_through_a_helper_is_not_reported() {
    assert_eq!(lines("OBL_UNSATISFIED_OBLIGATION", HELPERS, &[]), vec![21, 30, 39, 48]);
    assert_eq!(
        lines("OBL_UNSATISFIED_OBLIGATION", HELPERS, &["--spotbugs-exact"]),
        vec![11, 21, 30, 39, 48]
    );
}
