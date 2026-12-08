package nullflow;

/** A class named `Objects` in scope: the fix names `java.util.Objects` in full. */
class Shadowed {
  static class Objects {}

  @Override
  public boolean equals(Object o) {
    return o instanceof Shadowed;
  }

  @Override
  public int hashCode() {
    return 1;
  }

  boolean compared(Shadowed a, Shadowed b) {
    return a == b;
  }
}
