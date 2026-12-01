package n;

/** Which statements of a try body can throw, as the Checker Framework graph has them. */
class TryEdges {
  @Nullable Object nf;

  void take(Object o) {}

  void arrayCreation(int k) {
    try {
      int[] a = new int[k];
    } catch (Error e) {
      Object o = nf;
      o.toString();
    }
  }

  void division(int x) {
    try {
      int q = x / x;
    } catch (Throwable e) {
      Object o = nf;
      o.toString();
    }
  }

  void unboxing(@Nullable Integer b) {
    try {
      int y = b;
    } catch (Error e) {
      Object o = nf;
      o.toString();
    }
  }

  void access(int[] a) {
    try {
      int z = a[0];
    } catch (Error e) {
      Object o = nf;
      o.toString();
    }
  }

  void fieldRead() {
    try {
      Object q = this.nf;
    } catch (Exception e) {
      Object o = nf;
      o.toString();
    }
  }
}
