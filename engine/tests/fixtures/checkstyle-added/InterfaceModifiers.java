public interface InterfaceModifiers {
  public int A = 1;
  static int B = 1;
  final int C = 1;
  public static final int D = 1;
  int E = 1;
  public void f();
  abstract void g();
  public abstract void h();
  public default void i() { }
  public static void j() { }
  private void k() { }
  private static void l() { }
  strictfp default void m() { }
  public class C1 { }
  static class C2 { }
  public static class C3 { }
  final class C4 { }
  public final static class C5 { public C5() { } }
  abstract class C6 { }
  public interface I1 { public void f(); }
  static interface I2 { }
  abstract interface I3 { }
  public static enum E1 { A }
  static @interface N1 { }
  public static record R1() { }
  @A public void n();
  public @A void o();
  @A public static final int F = 1;
  strictfp interface I4 { }
  sealed interface I5 permits X { }
  non-sealed class C7 { }
  protected class C8 { }
  static abstract class C9 { }
}
@interface Ann {
  public int A = 1;
  static final int B = 1;
  public int f();
  abstract int g() default 1;
  public abstract int h();
  static class C { }
  public enum E { }
  static interface J { }
}
abstract interface Ab { }
strictfp class S1 { }
final strictfp class S2 { strictfp void f() { } strictfp static void g() {} }
strictfp enum S3 { A }
strictfp interface S4 { }
strictfp record S5() { }
strictfp @interface S6 { }
static enum T1 { }
static record T2() { }
static interface T3 { }
final record T4() { final void f() { } static final void g() { } public T4 { } public final int h() { return
  1; } final class Z { } final static int Q = 1; }
abstract @interface T5 { }
