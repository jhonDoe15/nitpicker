//! Error Prone checks of calls and dropped values hardened against false positives: each case pairs the shape that is
//! no longer reported with a twin that still is. See the known differences in
//! docs/java-preset/error-prone-and-nullaway.md.
#[path = "support/errorprone_lines.rs"]
mod errorprone_lines;

use errorprone_lines::lines;

const MOCKITO_STUBBER: &str = "package org.mockito.stubbing;

public interface Stubber {
  <T> T when(T mock);
}
";

const MOCKITO_ONGOING: &str = "package org.mockito.stubbing;

public interface OngoingStubbing<T> {
  OngoingStubbing<T> thenReturn(T value);
}
";

const MOCKED_STATIC_API: &str = "package org.mockito;

import org.mockito.stubbing.OngoingStubbing;
import org.mockito.verification.VerificationMode;

public interface MockedStatic<T> extends AutoCloseable {
  @FunctionalInterface
  interface Verification {
    void apply() throws Throwable;
  }
  <S> OngoingStubbing<S> when(Verification verification);
  void verify(Verification verification);
  void verify(Verification verification, VerificationMode mode);
  @Override void close();
}
";

const MOCKED_STATIC_MOCKITO: &str = "package org.mockito;

import org.mockito.verification.VerificationMode;

public class Mockito {
  public static <T> MockedStatic<T> mockStatic(Class<T> type) { return null; }
  public static VerificationMode times(int count) { return null; }
}
";

const MOCKED_STATIC_TEST: &str = "package e;

import static org.mockito.Mockito.mockStatic;
import static org.mockito.Mockito.times;
import java.util.List;
import org.mockito.MockedStatic;

class MockedStaticTest {
  static class Texts {
    static List<String> split(String input) { return List.of(input); }
    static String defaultTag() { return \"a\"; }
  }

  void skipped(String input) {
    try (MockedStatic<Texts> mocked = mockStatic(Texts.class)) {
      mocked.when(() -> Texts.split(input)).thenReturn(List.of(\"a\"));
      mocked.when(() -> { Texts.split(input); }).thenReturn(List.of(\"a\"));
      mocked.verify(() -> Texts.split(input));
      mocked.verify(() -> Texts.split(input), times(1));
      mocked.when(Texts::defaultTag).thenReturn(\"x\");
      mocked.verify(Texts::defaultTag, times(1));
    }
  }

  void reported(String input) {
    try (MockedStatic<Texts> mocked = mockStatic(Texts.class)) {
      Texts.split(input);
      mocked.when(() -> {
        Texts.split(input);
        Texts.defaultTag();
      }).thenReturn(List.of(\"a\"));
      Runnable r = () -> Texts.split(input);
      r.run();
    }
  }
}
";

#[test]
fn check_return_value_skips_mocked_static_when_and_verify() {
    let files = [
        ("org/mockito/MockedStatic.java", MOCKED_STATIC_API),
        ("org/mockito/Mockito.java", MOCKED_STATIC_MOCKITO),
        ("org/mockito/stubbing/OngoingStubbing.java", MOCKITO_ONGOING),
        (
            "org/mockito/verification/VerificationMode.java",
            "package org.mockito.verification; public interface VerificationMode {}",
        ),
        ("e/MockedStaticTest.java", MOCKED_STATIC_TEST),
    ];
    assert_eq!(
        lines("CheckReturnValue", &files, &["--checkreturnvalue-packages", "e"]),
        vec![27, 29, 30, 32]
    );
}

const ANSWER_MOCKITO: &str = "package org.mockito;

import org.mockito.stubbing.Answer;
import org.mockito.stubbing.OngoingStubbing;
import org.mockito.stubbing.Stubber;

public class Mockito {
  public static <T> T mock(Class<T> type) { return null; }
  public static Stubber doAnswer(Answer<?> answer) { return null; }
  public static <T> OngoingStubbing<T> when(T call) { return null; }
}
";

const ANSWER_BDD: &str = "package org.mockito;

import org.mockito.stubbing.Answer;

public class BDDMockito {
  public interface BDDMyOngoingStubbing<T> {
    BDDMyOngoingStubbing<T> willAnswer(Answer<?> answer);
    BDDMyOngoingStubbing<T> will(Answer<?> answer);
  }
  public interface BDDStubber {
    <T> T given(T mock);
  }
  public static <T> BDDMyOngoingStubbing<T> given(T call) { return null; }
  public static BDDStubber willAnswer(Answer<?> answer) { return null; }
  public static BDDStubber will(Answer<?> answer) { return null; }
}
";

const ANSWER_ONGOING: &str = "package org.mockito.stubbing;

public interface OngoingStubbing<T> {
  OngoingStubbing<T> thenReturn(T value);
  OngoingStubbing<T> thenAnswer(Answer<?> answer);
  OngoingStubbing<T> then(Answer<?> answer);
}
";

const ANSWER_TEST: &str = "package e;

import static org.mockito.BDDMockito.given;
import static org.mockito.BDDMockito.willAnswer;
import static org.mockito.Mockito.doAnswer;
import static org.mockito.Mockito.mock;
import static org.mockito.Mockito.when;
import java.util.List;
import org.mockito.invocation.InvocationOnMock;
import org.mockito.stubbing.Answer;

class AnswerTest {
  static class Pump { int run(String job) { return 1; } }
  static class Job { int start() { return 0; } }
  static class Loader {
    int loadMany(List<String> keys) { return 0; }
    int loadSingle(String key) { return 1; }
  }
  static class BaseAnswer implements Answer<Integer> {
    BaseAnswer(int seed) {}
    @Override public Integer answer(InvocationOnMock inv) { return 0; }
  }
  static Answer<Integer> wrap(int value) { return inv -> value; }

  void skipped(List<String> keys) {
    Pump pump = mock(Pump.class);
    Job job = mock(Job.class);
    Loader loader = mock(Loader.class);
    when(job.start()).thenAnswer(inv -> pump.run(\"a\"));
    when(loader.loadMany(keys)).thenAnswer(inv -> {
      int n = 0;
      for (String k : keys) n += loader.loadSingle(k);
      return n;
    });
    when(job.start()).then(inv -> pump.run(\"b\"));
    doAnswer(inv -> pump.run(\"c\")).when(job).start();
    given(job.start()).willAnswer(inv -> pump.run(\"d\"));
    willAnswer(inv -> pump.run(\"e\")).given(job).start();
    org.mockito.BDDMockito.will(inv -> pump.run(\"g\")).given(job).start();
    when(job.start()).thenAnswer(new Answer<Integer>() {
      @Override public Integer answer(InvocationOnMock inv) {
        return pump.run(\"f\");
      }
    });
  }

  void reported() {
    Pump pump = mock(Pump.class);
    Job job = mock(Job.class);
    pump.run(\"direct\");
    when(job.start()).thenAnswer(wrap(pump.run(\"arg\")));
    when(job.start()).thenAnswer(new BaseAnswer(pump.run(\"ctor\")) {
      @Override public Integer answer(InvocationOnMock inv) {
        return pump.run(\"body\");
      }
    });
  }
}
";

#[test]
fn direct_invocation_on_mock_skips_calls_inside_answer_callbacks() {
    let files = [
        ("org/mockito/Mockito.java", ANSWER_MOCKITO),
        ("org/mockito/BDDMockito.java", ANSWER_BDD),
        (
            "org/mockito/invocation/InvocationOnMock.java",
            "package org.mockito.invocation; public interface InvocationOnMock {}",
        ),
        (
            "org/mockito/stubbing/Answer.java",
            "package org.mockito.stubbing; @FunctionalInterface public interface Answer<T> { T answer(org.mockito.invocation.InvocationOnMock invocation); }",
        ),
        ("org/mockito/stubbing/Stubber.java", MOCKITO_STUBBER),
        ("org/mockito/stubbing/OngoingStubbing.java", ANSWER_ONGOING),
        ("e/AnswerTest.java", ANSWER_TEST),
    ];
    assert_eq!(lines("DirectInvocationOnMock", &files, &[]), vec![50, 51, 52]);
}

const THROW_ASSERTION_ASSERTJ: &str = "package org.assertj.core.api;

public class Assertions {
  public static ThrowableAssert assertThatThrownBy(ThrowableAssert.ThrowingCallable callable) { return null; }
  public static ThrowableAssert assertThatCode(ThrowableAssert.ThrowingCallable callable) { return null; }
  public static ThrowableAssert.NotThrown assertThatNoException() { return null; }
}
";

const THROW_ASSERTION_ASSERTJ_TYPE: &str = "package org.assertj.core.api;

public class ThrowableAssert {
  @FunctionalInterface
  public interface ThrowingCallable {
    void call() throws Throwable;
  }
  public ThrowableAssert hasMessageContaining(String value) { return this; }
  public void doesNotThrowAnyException() {}
  public ThrowableAssert as(String description) { return this; }
  public static class NotThrown { public void isThrownBy(ThrowingCallable callable) {} }
}
";

const THROW_ASSERTION_JUNIT: &str = "package org.junit.jupiter.api;

import org.junit.jupiter.api.function.Executable;

public class Assertions {
  public static <T extends Throwable> T assertThrows(Class<T> type, Executable executable) { return null; }
  public static void assertDoesNotThrow(Executable executable) {}
}
";

const THROW_ASSERTION_TEST: &str = "package e;

import static org.assertj.core.api.Assertions.assertThatCode;
import static org.assertj.core.api.Assertions.assertThatThrownBy;
import static org.junit.jupiter.api.Assertions.assertDoesNotThrow;
import static org.junit.jupiter.api.Assertions.assertThrows;
import java.util.Iterator;
import java.util.List;
import java.util.function.Function;
import org.junit.jupiter.api.function.Executable;

class ThrowAssertionTest {
  interface Reader { Iterator<String> iterate(); }
  interface Store { <T> T readWith(Function<Reader, T> fn); }
  void noop() {}

  void skipped(Store store, List<String> list) {
    assertThatThrownBy(() -> store.readWith(r -> {
      var it = r.iterate();
      it.hasNext();
      return null;
    })).hasMessageContaining(\"required\");
    assertThrows(IllegalStateException.class, () -> {
      list.size();
      noop();
    });
    assertThatCode(() -> store.readWith(r -> {
      r.iterate().hasNext();
      return null;
    })).hasMessageContaining(\"required\");
    assertThrows(IllegalStateException.class, new Executable() {
      @Override public void execute() {
        list.size();
        noop();
      }
    });
  }

  void reported(Store store, List<String> list) {
    store.readWith(r -> {
      var it = r.iterate();
      it.hasNext();
      return null;
    });
    list.size();
    assertDoesNotThrow(() -> {
      list.size();
      noop();
    });
    assertThatCode(() -> {
      list.size();
      noop();
    }).doesNotThrowAnyException();
    org.assertj.core.api.Assertions.assertThatNoException().isThrownBy(() -> { list.size(); noop(); });
    assertThatCode(() -> { list.size(); noop(); }).as(\"quiet\").doesNotThrowAnyException();
    catchException(() -> { list.size(); noop(); });
  }

  static void catchException(Runnable action) {}
}
";

#[test]
fn return_value_ignored_skips_calls_in_throw_assertion_lambdas() {
    let files = [
        ("org/assertj/core/api/Assertions.java", THROW_ASSERTION_ASSERTJ),
        (
            "org/assertj/core/api/ThrowableAssert.java",
            THROW_ASSERTION_ASSERTJ_TYPE,
        ),
        ("org/junit/jupiter/api/Assertions.java", THROW_ASSERTION_JUNIT),
        (
            "org/junit/jupiter/api/function/Executable.java",
            "package org.junit.jupiter.api.function; @FunctionalInterface public interface Executable { void execute() throws Throwable; }",
        ),
        ("e/ThrowAssertionTest.java", THROW_ASSERTION_TEST),
    ];
    assert_eq!(
        lines("ReturnValueIgnored", &files, &[]),
        vec![42, 45, 47, 51, 54, 55, 56]
    );
}
