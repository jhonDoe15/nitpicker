package nullness;

import java.util.List;

class Selectors {
  Object f;
  Object g() { return null; }
  void a(Object x) {
    switch (x) { case String s -> {} default -> {} }
    Object y = x;
  }
  void b() {
    Object x = g();
    switch (x) { case String s -> {} default -> {} }
    Object y = x;
  }
  void c(List<Object> l) {
    for (Object x : l) {
      switch (x) { case String s -> {} default -> {} }
      Object y = x;
    }
  }
  void d(Object x) {
    switch (x) { case String s: break; default: break; }
    Object y = x;
  }
  int e(Object x) {
    int r = switch (x) { case String s -> 1; default -> 2; };
    Object y = x;
    return r;
  }
  void f() {
    switch (f) { case String s -> {} default -> {} }
    Object y = f;
  }
  void h(Object x) {
    switch (x) {
      case String s -> { Object in = x; }
      case Integer i -> { Object in2 = x; }
      default -> { Object in3 = x; }
    }
  }
  void i(Object x) {
    switch (x) { case String s -> {} case Object o -> {} }
    Object y = x;
  }
  void j(String x) {
    switch (x) { case "a" -> {} default -> {} }
    Object y = x;
  }
  void k(Object x) {
    switch (x) { case String s when s.isEmpty() -> {} default -> {} }
    Object y = x;
  }
}

class BoxedSelectors {
  void a(Integer x) {
    switch (x) { case Integer i when i > 0 -> {} default -> {} }
    Object y = x;
  }
  void b(Integer x) {
    switch (x) { case 1 -> {} default -> {} }
    Object y = x;
  }
  void c(Integer x) {
    switch (x) { case 1: break; default: break; }
    Object y = x;
  }
  void d(Object x) {
    switch (x) { case null -> {} case String s -> {} default -> {} }
    Object y = x;
  }
  enum E { A, B }
  void e(E x) {
    switch (x) { case A -> {} default -> {} }
    Object y = x;
  }
  sealed interface I permits P, Q {}
  record P(int a) implements I {}
  record Q() implements I {}
  void f(I x) {
    switch (x) { case P(int a) -> {} case Q q -> {} }
    Object y = x;
  }
  int g(I x) {
    return switch (x) { case P p -> p.a(); case Q q -> 0; } + (x == null ? 1 : 0);
  }
}
