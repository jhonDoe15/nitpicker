//! The checks this sample reaches must not walk the whole file for one member: that way a class of 24,000 generated
//! lines took 265 s.
use super::ErrorProne;
use crate::engine::source::FILE_WALKS;
use crate::java::test_run::run;

fn generated(members: usize) -> String {
    let body: String = (0..members)
        .map(|at| {
            format!(
                "  public static final int FIELD{at}_NUMBER = {at};\n  public static final int SUM{at} = FIELD{at}_NUMBER + 1;\n  private Integer value{at}_;\n  private Object Bad_name{at};\n  int read{at}(Object o) {{\n    Integer boxed{at} = 1;\n    if (o instanceof String text{at}) {{\n      return text{at}.length() + boxed{at};\n    }}\n    return value{at}_ + SUM{at};\n  }}\n"
            )
        })
        .collect();
    let shapes: String = (0..members).map(shape).collect();
    format!(
        "package p;\n\nimport com.google.common.base.Preconditions;\nimport java.nio.ByteBuffer;\nimport java.text.SimpleDateFormat;\nimport java.time.LocalDateTime;\nimport org.jspecify.annotations.NullMarked;\nimport org.junit.jupiter.api.Test;\nimport static org.junit.Assert.assertThrows;\n\n@NullMarked\npublic class Gen {{\n{body}{shapes}}}\n"
    )
}

/// One member for each lookup by name that a check or its fix makes.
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

/// The sample class and the library types its lookups need.
fn sources(members: usize) -> Vec<(&'static str, String)> {
    let libraries = [
        ("Preconditions.java", "package com.google.common.base; public final class Preconditions { public static <T> T checkNotNull(T value) { return value; } }"),
        ("ByteBuffer.java", "package java.nio; public abstract class ByteBuffer { public static ByteBuffer allocate(int size) { return null; } public final byte[] array() { return null; } }"),
        ("LocalDateTime.java", "package java.time; public final class LocalDateTime { public static LocalDateTime now() { return null; } }"),
        ("Assert.java", "package org.junit; public class Assert { public static <T extends Throwable> T assertThrows(Class<T> type, ThrowingRunnable code) { return null; } }"),
        ("ThrowingRunnable.java", "package org.junit; public interface ThrowingRunnable { void run() throws Throwable; }"),
        ("Test.java", "package org.junit.jupiter.api; public @interface Test {}"),
        ("Row.java", "package p; record Row(java.time.LocalDateTime seen) {}"),
        ("Box.java", "package p; class Box<T> { T get() { return null; } }"),
    ];
    let mut sources = vec![("Gen.java", generated(members))];
    sources.extend(libraries.map(|(name, text)| (name, text.to_string())));
    sources
}

fn walks(members: usize) -> usize {
    FILE_WALKS.with(|walks| walks.set(0));
    run(
        &format!("walks-{members}"),
        &sources(members),
        &ErrorProne,
    );
    FILE_WALKS.with(std::cell::Cell::get)
}

#[test]
fn many_members_walk_the_file_as_often_as_few() {
    assert_eq!(walks(40), walks(2));
}
