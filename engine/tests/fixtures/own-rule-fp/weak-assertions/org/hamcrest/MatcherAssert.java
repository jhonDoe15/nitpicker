package org.hamcrest;

public final class MatcherAssert {
  public static <T> void assertThat(T actual, Matcher<? super T> matcher) {}
  public static <T> void assertThat(String reason, T actual, Matcher<? super T> matcher) {}
}
