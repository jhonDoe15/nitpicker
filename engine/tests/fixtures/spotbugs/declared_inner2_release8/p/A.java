package p;
class B {
  class In { int g() { return 1; } }
  class In3 { }
  class In4 { }
  class In5 { }
  void m() { Object o = new In5(); }
  class In6 { void q() { In6 x = new In6(); } }
}
class Z extends B.In3 { Z(B b) { b.super(); } }
class Y { void m(B b) { Object o = b.new In4(); } }
class G<T> { static class S { class In7 { } } }
class H { class In8<U> { U u; } }
class K { class In9 { class Deeper { } } static class S2 { static class S3 { class In10 { } } } }
