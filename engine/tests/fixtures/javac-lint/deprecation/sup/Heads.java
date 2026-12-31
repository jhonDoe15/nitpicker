package sup;

class Heads {
  static class A implements Past<String> {}
  interface C extends Past<String> {}
  record D() implements Past<String> {}
  enum E implements Past<String> { X }
  Object g = new Past<String>() {};
  static class Ok<T> {}
  static class H extends Ok<Old<String>> {}
  static class J extends sup.Old<String> {}
  static class K<T extends Old<String>> {}
  Old<String> h(Old<String> p) { return new Old<String>(); }
}
class Top extends Old<Integer> {}
class Ctor extends Old<Integer> {
  Ctor() {}
}
