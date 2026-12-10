package p;

class Elsewhere {
  static class Inner {
    int x;
  }

  void f(Inner i) {
    i.x++;
  }
}

class ElsewhereLocal {
  void g() {
    class Inner {
      void m() {}
    }
    Inner i = new Inner();
    i.m();
  }

  void h() {
    class Node {
      Node next;
    }
    new Node();
  }

  void k() {
    class Node {}
    new Node();
  }
}
