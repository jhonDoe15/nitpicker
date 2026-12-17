package org.junit;

import org.hamcrest.Matcher;

public final class Assert {
  public static void assertNotNull(Object object) {}
  public static void assertNotNull(String message, Object object) {}
  public static void assertEquals(Object expected, Object actual) {}
  public static void assertEquals(String message, Object expected, Object actual) {}
  public static void assertEquals(long expected, long actual) {}
  public static void assertTrue(boolean condition) {}
  public static void assertTrue(String message, boolean condition) {}
  public static void assertFalse(boolean condition) {}
  public static void assertFalse(String message, boolean condition) {}
  public static void assertNotEquals(Object unexpected, Object actual) {}
  public static <T> void assertThat(T actual, Matcher<? super T> matcher) {}
  public static <T> void assertThat(String reason, T actual, Matcher<? super T> matcher) {}
}
