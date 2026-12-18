package refeq;

import java.util.Objects;
import java.util.Optional;
import java.util.function.Supplier;

/** ReferenceEquality on left sides whose nullness depends on the dataflow: the fix names `Objects.equals` unless the left side is certain not to be null. */
class Receivers {
  static final Receivers NOTHING = null;
  final Receivers own = new Receivers();
  private Receivers field;

  Receivers make() {
    return new Receivers();
  }

  boolean plainParameter(Receivers a, Receivers b) {
    return a == b;
  }

  boolean dereferencedAfterwards(Receivers a, Receivers b) {
    boolean same = a == b;
    a.hashCode();
    return same;
  }

  boolean testedWrongWay(Receivers a, Receivers b) {
    if (a == null) {
      return a == b;
    }
    return false;
  }

  boolean asserted(Receivers a, Receivers b) {
    assert a != null;
    return a == b;
  }

  boolean dereferencedInAssert(Receivers a, Receivers b) {
    assert a.hashCode() > 0;
    return a == b;
  }

  boolean reassignedParameter(Receivers a, Receivers b) {
    a.hashCode();
    a = make();
    return a == b;
  }

  boolean localFromCall(Receivers b) {
    Receivers t = make();
    return t == b;
  }

  boolean reassignedLocal(Receivers b) {
    Receivers t = new Receivers();
    t = make();
    return t == b;
  }

  boolean reassignedInLoop(Receivers b, int n) {
    Receivers t = new Receivers();
    for (int i = 0; i < n; i++) {
      if (t == b) {
        return true;
      }
      t = make();
    }
    return false;
  }

  boolean capturedByLambda(Receivers b) {
    Receivers t = new Receivers();
    Supplier<Boolean> same = () -> t == b;
    return same.get();
  }

  boolean capturedByClass(Receivers b) {
    Receivers t = new Receivers();
    return new Object() {
      boolean same() {
        return t == b;
      }
    }.same();
  }

  boolean staticFinalNull(Receivers b) {
    return NOTHING == b;
  }

  boolean instanceFinalFromNew(Receivers b) {
    return own == b;
  }

  boolean plainField(Receivers b) {
    return field == b;
  }

  boolean thisField(Receivers b) {
    return this.field == b;
  }

  boolean call(Receivers b) {
    return make() == b;
  }

  boolean optional(Optional<String> a, Optional<String> b) {
    return a == b;
  }

  boolean orObjectsEquals(Receivers a, Receivers b) {
    return a == b || Objects.equals(a, b);
  }

  @Override
  @SuppressWarnings("EqualsHashCode")
  public boolean equals(Object other) {
    return other instanceof Receivers;
  }
}
