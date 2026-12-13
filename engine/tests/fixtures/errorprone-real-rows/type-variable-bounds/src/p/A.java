package p;
public class A {
  static class B { static int X = 1; static int f(){return 1;} }
  static class T { static int X=2; }
  <T extends B> int a(){ return T.X; }
  int c(){ class L<T extends B>{ int q(){ return T.X; } } return 0; }
  <T extends Thread> void e(){ int i = T.MAX_PRIORITY; }
  <T extends Thread> void e2(T t){ int i = t.MAX_PRIORITY; }
  <T extends java.util.ArrayList<String>> void e3(){ }
  interface I { int K = 3; }
  <T extends I> int e5(){ return T.K; }
  <T extends Object & I> int e6(){ return T.K; }
  <T extends I & Runnable> int e7(){ return T.K; }
  <T extends B, U extends T> int e8(){ return U.X; }
  <U extends T2, T2 extends B> int e9(){ return U.X; }
  static <T extends B> T g(){ return null; }
  <T extends B> int e11(){ T x = null; return T.X + x.X; }
  <T extends B> int e12(){ int T = 1; return T; }
}
