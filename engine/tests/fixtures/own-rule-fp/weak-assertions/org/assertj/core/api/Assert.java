package org.assertj.core.api;

import java.util.function.Consumer;
import java.util.function.Function;

public interface Assert<SELF extends Assert<SELF, ACTUAL>, ACTUAL> {
  SELF as(String description, Object... args);
  SELF describedAs(String description, Object... args);
  SELF isNotNull();
  SELF isNull();
  SELF isNotEmpty();
  SELF isEmpty();
  SELF isNotBlank();
  SELF isBlank();
  SELF isPresent();
  SELF isPositive();
  SELF isNotZero();
  SELF isZero();
  SELF isTrue();
  SELF isFalse();
  SELF isEqualTo(Object expected);
  SELF isNotEqualTo(Object other);
  SELF isSameAs(Object expected);
  SELF isEqualByComparingTo(Object expected);
  SELF isGreaterThan(int other);
  SELF isGreaterThanOrEqualTo(int other);
  SELF isLessThan(int other);
  SELF hasSize(int expected);
  SELF hasSizeGreaterThan(int boundary);
  SELF hasSizeGreaterThanOrEqualTo(int boundary);
  SELF hasSizeLessThan(int boundary);
  SELF hasSameSizeAs(Object other);
  SELF contains(Object... values);
  SELF containsExactly(Object... values);
  SELF containsExactlyInAnyOrder(Object... values);
  SELF startsWith(String prefix);
  SELF endsWith(String suffix);
  SELF matches(String regex);
  SELF isInstanceOf(Class<?> type);
  SELF hasValue(Object value);
  SELF hasFieldOrPropertyWithValue(String name, Object value);
  SELF returns(Object expected, Function<ACTUAL, ?> from);
  SELF extracting(Function<ACTUAL, ?> extractor);
  SELF satisfies(Consumer<ACTUAL> requirements);
  SELF size();
}
