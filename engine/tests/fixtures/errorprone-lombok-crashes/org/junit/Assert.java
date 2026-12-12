package org.junit;

public final class Assert {
  private Assert() {}

  public static void fail() {
    throw new AssertionError();
  }

  public static void assertEquals(long expected, long actual) {
    if (expected != actual) {
      fail();
    }
  }

  public static void assertEquals(Object expected, Object actual) {
    if (!expected.equals(actual)) {
      fail();
    }
  }
}
