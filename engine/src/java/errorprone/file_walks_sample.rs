//! A generated class with one member for each lookup by name that a check or its fix makes, and the types it uses.

const IMPORTS: &[&str] = &[
    "com.google.common.base.Preconditions",
    "com.google.errorprone.annotations.Immutable",
    "com.google.errorprone.annotations.concurrent.GuardedBy",
    "java.nio.ByteBuffer",
    "java.text.SimpleDateFormat",
    "java.time.LocalDateTime",
    "junit.framework.TestCase",
    "org.jspecify.annotations.NullMarked",
    "org.junit.jupiter.api.Test",
    "static org.junit.Assert.assertThrows",
];

/// Each library type: its file, package, declaration and members.
const LIBRARIES: &[(&str, &str, &str, &str)] = &[
    (
        "Preconditions.java",
        "com.google.common.base",
        "public final class Preconditions",
        "public static <T> T checkNotNull(T value) { return value; }",
    ),
    (
        "ByteBuffer.java",
        "java.nio",
        "public abstract class ByteBuffer",
        "public static ByteBuffer allocate(int size) { return null; }\n  public final byte[] array() { return null; }",
    ),
    (
        "LocalDateTime.java",
        "java.time",
        "public final class LocalDateTime",
        "public static LocalDateTime now() { return null; }",
    ),
    (
        "Assert.java",
        "org.junit",
        "public class Assert",
        "public static <T extends Throwable> T assertThrows(Class<T> type, ThrowingRunnable code) \
         {\n    return null;\n  }",
    ),
    (
        "ThrowingRunnable.java",
        "org.junit",
        "public interface ThrowingRunnable",
        "void run() throws Throwable;",
    ),
    ("Test.java", "org.junit.jupiter.api", "public @interface Test", ""),
    ("TestCase.java", "junit.framework", "public class TestCase", ""),
    (
        "GuardedBy.java",
        "com.google.errorprone.annotations.concurrent",
        "public @interface GuardedBy",
        "String value();",
    ),
    (
        "Immutable.java",
        "com.google.errorprone.annotations",
        "public @interface Immutable",
        "",
    ),
    ("Row.java", "p", "record Row(java.time.LocalDateTime seen)", ""),
    ("Box.java", "p", "class Box<T>", "T get() { return null; }"),
];

pub fn sources(members: usize) -> Vec<(&'static str, String)> {
    let mut sources = vec![("Gen.java", generated(members))];
    sources.extend(LIBRARIES.iter().map(|(file, package, declaration, body)| {
        (*file, format!("package {package};\n\n{declaration} {{\n  {body}\n}}\n"))
    }));
    sources
}

fn generated(members: usize) -> String {
    let imports: String = IMPORTS.iter().map(|name| format!("import {name};\n")).collect();
    let body: String = (0..members).map(|at| plain(at) + &shape(at)).collect();
    format!("package p;\n\n{imports}\n@NullMarked\npublic class Gen {{\n{body}}}\n")
}

fn plain(at: usize) -> String {
    format!(
        r#"  public static final int FIELD{at}_NUMBER = {at};
  public static final int SUM{at} = FIELD{at}_NUMBER + 1;
  private Integer value{at}_;
  private Object Bad_name{at};
  int read{at}(Object o) {{
    Integer boxed{at} = 1;
    if (o instanceof String text{at}) {{
      return text{at}.length() + boxed{at};
    }}
    return value{at}_ + SUM{at};
  }}
"#
    )
}

fn shape(at: usize) -> String {
    format!(
        r#"  private static final String FORMAT{at} = "YYYY";
  private static final int ZERO{at} = 0;
  private Integer boxLock{at} = 0;
  private Object lock{at} = new Object();
  private static Object shared{at};
  private static final Runnable TASK{at} = new Runnable() {{
    @Override public void run() {{}}
  }};
  private LocalDateTime seen{at};
  private Exception thrown{at};
  private static ByteBuffer make{at}() {{
    return ByteBuffer.allocate(1);
  }}
  private ByteBuffer held{at} = make{at}();
  static final class Holder{at} {{
    static ByteBuffer shared;
  }}
  private Box<String> box{at};
  @GuardedBy("this")
  private int guarded{at};
  static final class Case{at} extends TestCase {{
    public void tesName() {{}}
  }}
  @Immutable
  static final class Frozen{at}<T> {{
    private final T held = null;
  }}
  @Test
  void time{at}() {{
    new Row(LocalDateTime.now());
  }}
  void use{at}(Object o) {{
    new SimpleDateFormat(FORMAT{at});
    boolean zero = Integer.compare({at}, 1) > ZERO{at};
    synchronized (boxLock{at}) {{}}
    synchronized (lock{at}) {{}}
    shared{at} = o;
    TASK{at}.run();
    seen{at} = LocalDateTime.now();
    assertThrows(Exception.class, () -> this.thrown{at}.toString());
    Preconditions.checkNotNull("name{at}");
    new String(new byte[0], "UTF-8");
    java.io.Console console{at} = System.console();
    if (console{at} != null) {{}}
    guarded{at}++;
    held{at}.array();
    Gen.Holder{at}.shared.array();
    ByteBuffer local{at} = make{at}();
    local{at}.array();
    Preconditions.checkNotNull(o.hashCode() > {at});
    assertThrows(Exception.class, () -> box{at}.get().toString());
    if (lock{at} == null) {{}}
  }}
"#
    )
}
