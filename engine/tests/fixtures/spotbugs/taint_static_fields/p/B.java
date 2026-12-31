package p;
import java.util.*; import java.util.concurrent.atomic.*;
class B { static org.slf4j.Logger l; char[] fc; AtomicLong al = new AtomicLong(); EE ee; char ch; int[] fi; static final char[] SC = {'a'};
enum EE { X, Y { public String toString() { return "y"; } } ; } enum EF { X; public String toString() { return "a"; } }
void a(Long sid) { sid = al.get(); l.info("{}", sid); }
void b(long x) { Long y = x; l.info("{}", y); }
void c(java.io.Reader r) throws Exception { char[] c = new char[1]; r.read(c); l.info("{}", c[0]); }
void d(char[] c) { l.info("{}", c[0]); }
void e() { l.info("{}", fc[0]); }
void f() { l.info("{}", ch); }
void g(char c) { l.info("{}", c); }
void h(char c) { StringBuilder b = new StringBuilder(); b.append(c); l.info(b.toString()); }
void i(char[] c) { StringBuilder b = new StringBuilder(); b.append(c[0]); l.info(b.toString()); }
void j(String s) { StringBuilder b = new StringBuilder(); b.append(s.charAt(0)); l.info(b.toString()); }
void k(char[] c) { StringBuilder b = new StringBuilder(); b.append(c); l.info(b.toString()); }
void m() { StringBuilder b = new StringBuilder(); b.append(fc); l.info(b.toString()); }
void n(java.io.Reader r) throws Exception { char[] c = new char[1]; r.read(c); StringBuilder b = new StringBuilder(); b.append(c); l.info(b.toString()); }
void o(EE x) { l.info(x.toString()); }
void p() { l.info(ee.toString()); }
void q() { l.info(EE.X.toString()); }
void r(EF x) { l.info(x.toString()); }
void s(Enum<?> x) { l.info(x.toString()); }
void t(Thread.State x) { l.info(x.toString()); }
void u(EE x) { l.info(x.name()); }
void v(EE x) { l.info(x.toString().toLowerCase()); }
void w(EE x) { l.info(String.valueOf(x)); }
void x(int x) { l.info(Integer.toString(x)); l.info("{}", Integer.valueOf(x)); }
void y(Long x) { long v = x; Long w = v; l.info("{}", w); }
void z(Integer x) { x++; l.info("{}", x); }
void aa(Long x) { x += 1; l.info("{}", x); }
void ab(Integer x) { l.info("{}", x + 1); }
void ac(boolean f, Integer x) { l.info("{}", f ? 1 : 2); l.info("a{}", f ? x : 2); }
void ad() { for (int i : fi) l.info("{}", i); }
void ae() { for (char i : fc) l.info("{}", i); }
void af(String s) { for (char i : s.toCharArray()) l.info("{}", i); }
void ag(String s) { l.info("{}", s.charAt(0)); }
void ah() { l.info("{}", SC[0]); }
void ai() { l.info(new String(SC)); }
void aj(char c) { char d = c; Character e = d; l.info("{}", e); }
void ak(char c) { l.info("{}", (char) (c + 1)); }
Long box(long x) { return x; }
void al(java.util.function.Supplier<EE> x) { l.info(x.get().toString()); }
static class Th extends Thread { } static class Fi extends java.io.File { Fi() { super("a"); } } static class Pr extends Properties { }
void am(Th x) { l.info(x.getName()); l.info("a{}", x.toString()); }
void an(Fi x) { l.info(x.getName()); }
void ao() { l.info(new Fi().getName()); }
void ap() { l.info(new Pr().getProperty("a")); }
}
