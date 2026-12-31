package p;

class Qualified {
  void drop() {}

  class Inner {
    boolean same(Item left, Item right) {
      Qualified.this.drop();
      return left == right;
    }
  }
}
