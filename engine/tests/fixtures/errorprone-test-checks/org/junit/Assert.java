package org.junit;

public class Assert {
  public static void assertTrue(boolean condition) {}

  public static void assertTrue(String message, boolean condition) {}

  public static void assertEquals(Object expected, Object actual) {}

  public static void fail(String message) {}

  public static void fail() {}

  public static <T extends Throwable> T assertThrows(Class<T> expectedThrowable, org.junit.function.ThrowingRunnable runnable) {
    return null;
  }
}
