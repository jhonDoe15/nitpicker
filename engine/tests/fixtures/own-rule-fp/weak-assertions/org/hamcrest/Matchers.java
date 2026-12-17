package org.hamcrest;

public final class Matchers {
  public static <T> Matcher<T> is(Matcher<T> matcher) { return matcher; }
  public static <T> Matcher<T> is(T value) { return null; }
  public static <T> Matcher<T> not(Matcher<T> matcher) { return matcher; }
  public static Matcher<Object> notNullValue() { return null; }
  public static Matcher<Object> nullValue() { return null; }
  public static <T> Matcher<T> equalTo(T operand) { return null; }
  public static Matcher<Object> empty() { return null; }
  public static Matcher<String> emptyString() { return null; }
  public static Matcher<Object> hasSize(int size) { return null; }
  public static Matcher<Object> contains(Object... items) { return null; }
  public static Matcher<Integer> greaterThan(int value) { return null; }
}
