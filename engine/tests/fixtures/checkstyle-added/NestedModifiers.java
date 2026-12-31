public class A1 { public A1() { } protected class A { public A() { } public class B { public B() { } }
  protected class C { public C() { } } class D { public D() { } class E { public E() { } } protected class F {
  public F() { } } } } }
public class A2 { public enum E { A; public void f() {} public class G { public G() { } } } public interface I
  { class H { public H() { } } } @interface J { class K { public K() { } } } public @interface J2 { class K {
  public K() { } } } }
public class A3 { record L(int a) { public L(long b) { this(1); } public L { } } protected record M(int a) {
  public M { } } public record N(int a) { public N { } public N(long x) { this(1); } } record O(int a) {
  public O(int a) { this.a = a; } } }
public class A5 { strictfp void f() { } strictfp class Q { } public strictfp interface R { } strictfp enum T {
  }  strictfp record U() { } strictfp A5() { } }
public class A6 { void g() { strictfp class V { } abstract class W { } enum X { } public class Y { public Y()
  { } } } static { final class Y { final void f() { } } } }
enum A7 { X { static final void a() { } private final void b() { } static class C { final void d() { } } },
  Y() { }; static final void s() { } final void t() { } private final void u() { } public static final void
  v() { } private A7() { } A7(int a) { } @A private A7(long a) { } protected A7(byte b) { } final static int Q
  = 1; static void w() { } final static void x() { } }
class A8 { static final void s() { } private static final void t() { } public final void u() { } private final
  int v = 1; static class B { static final void s() { } } }
final class A9 { static final void s() { } final int v = 1; class N { final void x() { } static final void y()
  { } } enum E { ; static final void z() { } final void zz() { } } record R() { final void z() { } } interface
  I { static final void q() { } } public A9() { } abstract class Z { final void a() { } } @Override public
  final String toString() { return ""; } final <T> void g() { } }
record B1(int a) { static final void s() { } private final void t() { } @SafeVarargs private final void t(A...
  a) { } public B1(long a) { this(1); } public B1 { } }
interface B3 { class C { static class D { } static interface E { } public void f() { } public D g; static int
  h; final static int i = 1; private static final int j = 1; } enum E { A; static int B; public void c() { }
  static class D { } } record R() { static int B; } }
class B4 { void f() { int _ = 1; final int _ = 1, _ = 2; try (final var _ = a) { } try (final A a = b; final
  var _ = c) { } catch (final E | F _) { } for (final int _ = 0; ; ) { } for (int _ : a) { } g((final A _,
  final B b) -> 1); }  final int _ = 1; }
@A final record B5() { } @A(1) @B(2) static enum B6 { A } abstract static interface B7 { } public static final
  record B8() { } static public strictfp enum B9 { } static abstract strictfp class C1 { } static class C2 { }
  final class C3 { }
public final class B6 { public B6() { } private static class X extends Y { public X() { super(); } } private
  abstract static class Z { public Z() { } private Z(int a) { } } static public class W { public W() { }
  static class V { public V() { } } } class N { protected N() { } N(int a) { } @Inject public N(byte b) { } }
  }
class B7 { class A implements Externalizable { public A() { } } static class B extends C implements
  java.io.Externalizable, D { public B() { } B(int a) { } } static class S implements Serializable { public
  S() { } } }
public interface B8 { public class A { public A() { } } class B { public B() { } } static class C { public C()
  { } class D { public D() { } } public class E { public E() { } } } enum F { A; public class G { public G() {
  } } class H { public H() { } } } interface I { class J { public J() { } } } private class K { public K() { }
  } }
class B9 { void f() { new Object() { final void a() { new Object() { final void b() { } }; } class Q { final
  void c() { } } }; } static final class R { static { final int a = 1; } R() { final int b = 1; } final R
  self; private final void x() { } } final class S { @SafeVarargs @A final void a(B... b) { } } @SafeVarargs
  private final void p(A... a) { } @SafeVarargs static final void q(A... a) { } }
class C1 { public abstract static @interface X { public static final int a = 1; } protected static enum Y { }
  public strictfp abstract interface Z { public abstract static class W { } abstract @interface V { } }
  abstract static class U { public abstract void f(); } non-sealed static class T { } static final enum M { }
  }
abstract class D1 {
  abstract void a(final int a, final @A int... b);
  native void b(final int a);
  interface I { void c(final int a); default void d(final int a) { } static void e(final int _) { } }
  @interface J { int f(); }
  void g(final D1 this, final int a) { }
  abstract void h(final int _, @A final int c);
  abstract void i(final D1 this);
  D1(final int a) { }
  record R(int a) { R(final int a, int b) { this(a); } }
}
