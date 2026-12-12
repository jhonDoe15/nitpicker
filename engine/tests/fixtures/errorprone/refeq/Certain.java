package refeq;

import java.util.Objects;
import java.util.function.Supplier;

/** ReferenceEquality where the left side is certain not to be null: the engine reports with the `equals` fix. */
class Certain {
  static final Certain SHARED = new Certain();
  static final String[] NAMES = new String[0];

  boolean selfIsNeverNull(Certain other) {
    return this == other;
  }

  boolean freshObject(Certain other) {
    return new Certain() != other;
  }

  boolean constantOnTheRight(String name) {
    return name == "x";
  }

  boolean concatenation(String a, String b) {
    return a + b == b;
  }

  boolean boxedValueOf(Integer b) {
    return Integer.valueOf(1) == b;
  }

  boolean dereferenced(Certain a, Certain b) {
    a.hashCode();
    return a == b;
  }

  boolean testedInIf(Certain a, Certain b) {
    if (a != null) {
      return a == b;
    }
    return false;
  }

  boolean testedInAnd(Certain a, Certain b) {
    return a != null && a == b;
  }

  boolean testedInTernary(Certain a, Certain b) {
    return a != null ? a != b : false;
  }

  boolean rejectedNull(Certain a, Certain b) {
    if (a == null) {
      throw new IllegalArgumentException();
    }
    return a == b;
  }

  boolean required(Certain a, Certain b) {
    Objects.requireNonNull(a);
    return a == b;
  }

  boolean localFromNew(Certain b) {
    Certain t = new Certain();
    return t == b;
  }

  boolean lambdaParameter(Certain b) {
    Supplier<Boolean> same = () -> {
      Certain t = new Certain();
      return t == b;
    };
    return same.get();
  }

  boolean staticFinalFromNew(Certain b) {
    return SHARED == b;
  }

  boolean staticFinalArray(Object b) {
    return NAMES == b;
  }

  boolean orEquals(Certain a, Certain b) {
    return a == b || a.equals(b);
  }

  @SuppressWarnings("ReferenceEquality")
  boolean suppressed(Certain a, Certain b) {
    return a == b;
  }

  @Override
  @SuppressWarnings("EqualsHashCode")
  public boolean equals(Object other) {
    return other instanceof Certain;
  }
}
