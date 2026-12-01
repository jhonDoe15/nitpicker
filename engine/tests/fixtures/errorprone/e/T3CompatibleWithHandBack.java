package e;

import com.google.errorprone.annotations.CompatibleWith;

class T3CompatibleWithHandBack<K> {
  <M> void method(@CompatibleWith("M") Object value, M other) {}

  class Inner {
    void outer(@CompatibleWith("K") Object key) {}
  }

  void calls(T3CompatibleWithHandBack<String> box, T3CompatibleWithHandBack<String>.Inner inner) {
    box.method("a", 1);
    inner.outer(1);
  }
}
