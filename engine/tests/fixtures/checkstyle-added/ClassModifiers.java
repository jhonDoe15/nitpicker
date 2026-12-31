class ClassModifiers {
  public ClassModifiers() { }
  protected ClassModifiers(int a) { }
  private ClassModifiers(long a) { }
  public void f() { }
  public static class A { public A() { } }
  static class B { public B() { } }
  protected static class C { public C() { } }
  private static class D { public D() { } }
  static enum E { X; public E() { } }
  static interface I { }
  static record R() { }
  static @interface N { }
  final void g(final int a) { }
  final static void h() { }
  private final void i() { }
  static final class F { final void f() { } private final void g() { } static final void h() { } @SafeVarargs
    final void i(A... a) { } @SafeVarargs private final void j(A... a) { } @SafeVarargs static final void
    k(A... a) { } }
  Object o = new Object() { final void f() { } static final void g() { } public final void h() { } final int x
    = 1; };
  void m() {
    static enum LE { }
    static record LR() { }
    static interface LI { }
    final record LF() { }
    final class LC { final void f() { } public LC() { } }
    class LD { public LD() { } }
    public class LE2 { public LE2() { } }
    try (final A a = b; A c = d) { }
    try (final var a = b) { final int z = 1; }
    for (final var _ : x) { }
    final var _ = x;
    switch (o) {   }
    F q = (final A _) -> 1;
    try { } catch (final Exception _) { }
    if (o instanceof final A _) { }
    if (o instanceof final A z) { }
  }
  enum G { P { final void f() { } }, Q; final void f() { } public G() { } private G(int a) { } public static
    class H { public H() { } } static final void s() { } }
  abstract class J { abstract void f(); public J() { } }
  final class K { @SafeVarargs public final void a(A... x) { } @Deprecated final void b() { } @SafeVarargs
    @Deprecated final void c(A... x) { } @java.lang.SafeVarargs final void d(A... x) { } @SafeVarargs private
    static final void e(A... x) { } }
  private final class L { class M { final void f() { } public M() { } } }
  sealed class U permits V { }
  static sealed interface W permits Y { }
  record RR(int a) { public RR { } static class RC { } final static void s() { } static record RN() { }
    @SafeVarargs final void sv(A... x) { } }
  private enum PE { ; private PE() { } }
  enum PF { ; private PF() { } }
}
public class Pub { public Pub() { } class In { public In() { } } public class Ip { public Ip() { } } protected
  class Iq { public Iq() { } } private class Ir { public Ir() { } } interface Ix { class Iy { public Iy() { }
  } } }
class Np { public static class Iz { public Iz() { } } interface Ja { class Jb { public Jb() { } } public class
  Jc { public Jc() { } } } }
class Se { public Se() { this(1); } Se(int a) { } }
class Ex implements java.io.Externalizable { public Ex() { } public Ex(int a) { } }
class Ey implements Externalizable { public Ey() { } }
