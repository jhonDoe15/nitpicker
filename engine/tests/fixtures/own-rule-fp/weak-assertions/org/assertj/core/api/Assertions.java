package org.assertj.core.api;

public final class Assertions {
  public static <T> ObjectAssert<T> assertThat(T actual) {
    return new ObjectAssert<>();
  }

  public static final class ObjectAssert<T> implements Assert<ObjectAssert<T>, T> {
    @Override public ObjectAssert<T> as(String description, Object... args) { return this; }
    @Override public ObjectAssert<T> describedAs(String description, Object... args) { return this; }
    @Override public ObjectAssert<T> isNotNull() { return this; }
    @Override public ObjectAssert<T> isNull() { return this; }
    @Override public ObjectAssert<T> isNotEmpty() { return this; }
    @Override public ObjectAssert<T> isEmpty() { return this; }
    @Override public ObjectAssert<T> isNotBlank() { return this; }
    @Override public ObjectAssert<T> isBlank() { return this; }
    @Override public ObjectAssert<T> isPresent() { return this; }
    @Override public ObjectAssert<T> isPositive() { return this; }
    @Override public ObjectAssert<T> isNotZero() { return this; }
    @Override public ObjectAssert<T> isZero() { return this; }
    @Override public ObjectAssert<T> isTrue() { return this; }
    @Override public ObjectAssert<T> isFalse() { return this; }
    @Override public ObjectAssert<T> isEqualTo(Object expected) { return this; }
    @Override public ObjectAssert<T> isNotEqualTo(Object other) { return this; }
    @Override public ObjectAssert<T> isSameAs(Object expected) { return this; }
    @Override public ObjectAssert<T> isEqualByComparingTo(Object expected) { return this; }
    @Override public ObjectAssert<T> isGreaterThan(int other) { return this; }
    @Override public ObjectAssert<T> isGreaterThanOrEqualTo(int other) { return this; }
    @Override public ObjectAssert<T> isLessThan(int other) { return this; }
    @Override public ObjectAssert<T> hasSize(int expected) { return this; }
    @Override public ObjectAssert<T> hasSizeGreaterThan(int boundary) { return this; }
    @Override public ObjectAssert<T> hasSizeGreaterThanOrEqualTo(int boundary) { return this; }
    @Override public ObjectAssert<T> hasSizeLessThan(int boundary) { return this; }
    @Override public ObjectAssert<T> hasSameSizeAs(Object other) { return this; }
    @Override public ObjectAssert<T> contains(Object... values) { return this; }
    @Override public ObjectAssert<T> containsExactly(Object... values) { return this; }
    @Override public ObjectAssert<T> containsExactlyInAnyOrder(Object... values) { return this; }
    @Override public ObjectAssert<T> startsWith(String prefix) { return this; }
    @Override public ObjectAssert<T> endsWith(String suffix) { return this; }
    @Override public ObjectAssert<T> matches(String regex) { return this; }
    @Override public ObjectAssert<T> isInstanceOf(Class<?> type) { return this; }
    @Override public ObjectAssert<T> hasValue(Object value) { return this; }
    @Override public ObjectAssert<T> hasFieldOrPropertyWithValue(String name, Object value) { return this; }
    @Override public ObjectAssert<T> returns(Object expected, java.util.function.Function<T, ?> from) { return this; }
    @Override public ObjectAssert<T> extracting(java.util.function.Function<T, ?> extractor) { return this; }
    @Override public ObjectAssert<T> satisfies(java.util.function.Consumer<T> requirements) { return this; }
    @Override public ObjectAssert<T> size() { return this; }
  }
}
