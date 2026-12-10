package p;

enum En {
  A {
    class Foo {}

    void f() {
      Foo x = null;
    }
  };
}

class Other {
  static class Foo {}

  void g(Foo y) {}
}
