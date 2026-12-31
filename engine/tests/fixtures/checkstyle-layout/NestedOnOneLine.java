class NestedOnOneLine { class U { } }
class N2 { static class U { } }
class N3 { enum U { A } }
class N4 { interface U { } }
class N5 { @interface U { } }
class N6 { record U() { } }
class N7 { void m() { class L { } } }
  class N8 { class V { } }
class N9 { class U { class V { } } }
class M1 { int a; class U { } }
class M2 { class U {
  } }
class M3 {
  int a; class U { }
  void f() { } class V { }
  void g() { int b; class W { } }
  void h() { if (a) { class X { } } }
      class Y { class Z { } }
  Object o = new Object() { class Q { } };
  { class R { } }
  Runnable r = () -> { class S { } };
}
interface M4 { class U { } }
enum M5 { A; class U { } }
enum M6 { A { class U { } } }
class M7 { <T> void f() { } class U<T> { } }
class M8 { ; class U { } }
