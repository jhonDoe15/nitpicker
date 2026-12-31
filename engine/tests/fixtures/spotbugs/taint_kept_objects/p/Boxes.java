package p;
import java.util.*;
class Boxes { static org.slf4j.Logger l; static native int num(); static native char ch(); Object of; static native Long lng();
void a(int c) { Object[] a = {c}; l.info("{}", a); }
void b(int c) { Object[] a = new Object[]{c, "b"}; l.info("{}", a); }
void c(int c) { Object[] a = new Object[1]; a[0] = c; l.info("{}", a); }
void d(boolean on, int c) { l.info("{}", on ? c : "none"); }
void e(boolean on, int c) { l.info("{}", on ? c : null); }
void f(int c) { Object o = c; l.info("{}", o); }
void g(int c) { Number o = c; l.info("{}", o); }
void h(int c) { Comparable<Integer> o = c; l.info("{}", o); }
void i(int c) { l.info("{}", (Object) c); }
static Object box(int i) { return i; }
void j(int c) { l.info("{}", box(c)); }
void k(int c) { of = c; l.info("{}", of); }
void m(char c) { Object o = c; l.info("{}", o); }
void n(char c) { Character o = c; l.info("{}", o); }
void o(char c) { Object[] a = {c}; l.info("{}", a); }
void p(int[] c) { Object[] a = {c[0]}; l.info("{}", a); }
void q(int c) { Object o; o = c; l.info("{}", o); }
void r(boolean on, int c, String s) { l.info("{}", on ? c : s); }
void s(int c) { Object o = switch (c) { case 1 -> c; default -> "x"; }; l.info("{}", o); }
void t(boolean c) { Object o = c; l.info("{}", o); }
void u(int[] c) { l.info("{}", c); }
void v(int[] c) { l.info("{}", c[0]); }
void w(int c) { java.util.function.Supplier<Object> z = () -> c; l.info("{}", z.get()); }
void x(int c) { int[] a = {c}; l.info("{}", a); }
void y(boolean on, int c, Integer d) { l.info("{}", on ? c : d); }
void z(boolean on, char c) { l.info("{}", on ? c : "none"); }
void aa(int c) { Object[][] a = {{c}}; l.info("{}", a); }
void ab(Integer c) { Object o = c; l.info("{}", o); }
void ac(Integer c) { int o = c; l.info("{}", o); }
void ad(int c) { l.info("{}", (Object) (Integer) c); }
}
