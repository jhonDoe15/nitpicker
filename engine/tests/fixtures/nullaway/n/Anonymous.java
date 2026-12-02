package n;

class Anonymous {
  static class Base {
    void ov(Object value) {}

    void m(Object value) {}
  }

  void plain() {
    new Base().ov(null);
  }

  void moreSpecificOverload() {
    new Base() {
      void ov(@Nullable String text) {}
    }.ov(null);
  }

  void onlyInBody() {
    new Base() {
      void extra(Object value) {}
    }.extra(null);
  }

  void throughVar() {
    var open = new Base() {
      @Override
      void m(@Nullable Object value) {}
    };
    open.m(null);
  }

  void throughVarOnlyInBody() {
    var closed = new Base() {
      void extra(Object value) {}
    };
    closed.extra(null);
  }
}
