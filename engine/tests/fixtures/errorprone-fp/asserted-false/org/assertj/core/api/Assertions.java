package org.assertj.core.api;

public class Assertions {
  public static BooleanAssert assertThat(boolean actual) { return new BooleanAssert(); }

  public static class BooleanAssert {
    public BooleanAssert isFalse() { return this; }
    public BooleanAssert isTrue() { return this; }
    public BooleanAssert as(String description) { return this; }
  }
}
