package nullflow;

import java.util.List;

/** ReferenceEquality whose fix depends on what the nullness analysis knows of the left side along the method. */
class Flow {
  static final Flow EMPTY = new Flow();
  static final Flow NOTHING = null;
  Flow next;

  @Override
  public boolean equals(Object o) {
    return o instanceof Flow;
  }

  @Override
  public int hashCode() {
    return 1;
  }

  Flow make() {
    return new Flow();
  }

  boolean assigned(Flow a, Flow b) {
    a = new Flow();
    return a == b;
  }

  boolean checkedAbove(Flow a, Flow b) {
    if (a == null) {
      return false;
    }
    return a == b;
  }

  boolean checkedBelow(Flow a, Flow b) {
    boolean same = a == b;
    if (a != null) {
      return same;
    }
    return a == b;
  }

  boolean dereferenced(Flow a, Flow b) {
    a.hashCode();
    return a == b;
  }

  boolean constants(Flow b) {
    return EMPTY == b || NOTHING == b;
  }

  boolean field(Flow b) {
    if (next != null) {
      return next == b;
    }
    return this.next == b;
  }

  boolean fieldWritten(Flow b) {
    next = new Flow();
    return next == b;
  }

  boolean loop(List<Flow> all, Flow b) {
    Flow last = null;
    for (Flow each : all) {
      if (each == b) {
        return true;
      }
      last = each;
    }
    return last == b;
  }

  boolean loopAfterIteration(List<Flow> all, Flow b) {
    for (Flow each : all) {
      each.hashCode();
    }
    return all.get(0) == b;
  }

  boolean whileLoop(Flow a, Flow b) {
    while (a != null) {
      if (a == b) {
        return true;
      }
      a = a.next;
    }
    return a == b;
  }

  boolean ternary(boolean flag, Flow a, Flow b) {
    Flow chosen = flag ? new Flow() : a;
    Flow made = flag ? new Flow() : make();
    return chosen == b || made == b;
  }

  boolean caught(Flow b) {
    Flow found = null;
    try {
      found = make();
    } catch (RuntimeException e) {
      return e == (Object) b;
    }
    return found == b;
  }

  boolean finallyBlock(Flow a, Flow b) {
    try {
      a = make();
    } finally {
      b.hashCode();
    }
    return a == b;
  }

  boolean asserted(Flow a, Flow b) {
    assert a != null;
    return a == b;
  }

  boolean pattern(Object o, Flow b) {
    if (o instanceof Flow f) {
      return f == b;
    }
    return false;
  }

  boolean switched(int kind, Flow a, Flow b) {
    switch (kind) {
      case 1:
        a = new Flow();
        break;
      default:
        return a == b;
    }
    return a == b;
  }

  boolean lambda(Flow a, Flow b) {
    a.hashCode();
    java.util.function.BooleanSupplier same = () -> a == b;
    return same.getAsBoolean();
  }

  boolean anonymous(Flow b) {
    Flow local = new Flow();
    return new Object() {
      boolean same() {
        return local == b;
      }
    }.same();
  }

  boolean qualified(Flow a, Flow b) {
    return java.util.Objects.nonNull(a) && a == b;
  }

  boolean required(Flow a, Flow b) {
    java.util.Objects.requireNonNull(a);
    return a == b;
  }

  boolean inConstant(Flow b) {
    return "x" == (Object) b;
  }
}
