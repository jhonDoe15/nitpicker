package p;

class Inside {
  class Inner {
    int x;
  }

  void f(Inner i) {
    i.x++;
  }

  void g() {
    class Inner {
      void m() {}
    }
    Inner i = new Inner();
    i.m();
  }
}
