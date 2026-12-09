package q;
import inla.Api;
class L {
  void m() { String Helper = "x"; Api.spread("y"); }
  void n() { Runnable r = () -> { int Helper = 1; Api.spread("z"); }; }
  void c() { try { } catch (RuntimeException Helper) { Api.spread("w"); } }
  void p(Object o) { if (o instanceof String Helper) { Api.spread("v"); } }
  void f() { for (int Helper = 0; Helper < 1; Helper++) { Api.spread("u"); } }
  void a(int Helper) { Api.spread("t"); }
}
class M { <T> M(T x) {} M(long millis) {} M(java.time.Duration d) {} M() { <String>this(5); } }
class N { int Helper; void m() { Api.spread("a"); } }
class O { Runnable r = () -> { int Helper = 0; Api.spread("b"); }; }
class P { void m() { int Helper = 0; class Loc { void k() { Api.spread("c"); } } } }
class R { void m() { int Helper = 0; Object o = new Object() { void k() { Api.spread("d"); } }; } }
record S(int Helper) { S { Api.spread("e"); } }
