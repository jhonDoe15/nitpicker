package org.junit.jupiter.api;

import java.util.function.Supplier;

public final class Assertions {
  public static void assertNotNull(Object actual) {}
  public static void assertNotNull(Object actual, String message) {}
  public static void assertNotNull(Object actual, Supplier<String> message) {}
  public static void assertNull(Object actual) {}
  public static void assertEquals(Object expected, Object actual) {}
  public static void assertEquals(Object expected, Object actual, String message) {}
  public static void assertEquals(int expected, int actual) {}
  public static void assertEquals(int expected, int actual, String message) {}
  public static void assertNotEquals(Object unexpected, Object actual) {}
  public static void assertNotEquals(int unexpected, int actual) {}
  public static void assertSame(Object expected, Object actual) {}
  public static void assertTrue(boolean condition) {}
  public static void assertTrue(boolean condition, String message) {}
  public static void assertFalse(boolean condition) {}
  public static void assertFalse(boolean condition, String message) {}
  public static void assertArrayEquals(Object[] expected, Object[] actual) {}
  public static void assertIterableEquals(Iterable<?> expected, Iterable<?> actual) {}
  public static <T> T assertInstanceOf(Class<T> expectedType, Object actualValue) { return null; }
  public static void assertAll(Runnable... executables) {}
}
