package org.assertj.core.api;

public class Assertions {
  public static AbstractZonedDateTimeAssert<?> assertThat(java.time.ZonedDateTime actual) { return new ZonedDateTimeAssert(); }
}
