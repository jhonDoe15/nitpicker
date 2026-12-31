package p;
import java.io.*;
class B {
  static class MyS extends PrintStream { MyS() { super(System.out); } }
  static class MyW extends PrintWriter { MyW() { super(System.out); } }
  MyW fw; PrintWriter pw; static PrintStream PS; MyW gw() { return fw; } PrintWriter gp() { return pw; }
  void a(Exception e) { e.printStackTrace(System.out); }
  void b(Exception e) { e.printStackTrace(System.err); }
  void c(Exception e) { e.printStackTrace(new PrintWriter(new StringWriter())); }
  void d(Exception e) { e.printStackTrace(fw); }
  void f(Exception e) { e.printStackTrace(pw); }
  void g(Exception e) { e.printStackTrace(gw()); }
  void h(Exception e) { e.printStackTrace(gp()); }
  void i(Exception e) { PrintWriter w = fw; e.printStackTrace(w); }
  void j(Exception e) { PrintWriter w = new MyW(); e.printStackTrace(w); }
  void k(Exception e) { PrintWriter w = new MyW(); w = pw; e.printStackTrace(w); }
  void l(Exception e, boolean z) { PrintWriter w = pw; if (z) w = fw; e.printStackTrace(w); }
  void m(Exception e, boolean z) { PrintWriter w = fw; if (z) w = pw; e.printStackTrace(w); }
  void n(Exception e, boolean z) { e.printStackTrace(z ? fw : pw); }
  void o(Exception e) { e.printStackTrace((PrintWriter) fw); }
  void p(Exception e, Object o) { e.printStackTrace((PrintWriter) o); }
  void q(Exception e, Object o) { e.printStackTrace((MyW) o); }
  void r(Exception e) { e.printStackTrace((PrintWriter) null); }
  void s(Exception e) { e.printStackTrace(PS); }
  void t(Exception e, PrintWriter[] x) { e.printStackTrace(x[0]); }
  void u(Exception e, java.util.List<PrintWriter> x) { e.printStackTrace(x.get(0)); }
  void v(Exception e) { try (PrintWriter w = new PrintWriter(new StringWriter())) { e.printStackTrace(w); } }
  void w(Exception e) { try (MyW w = new MyW()) { e.printStackTrace(w); } }
  void x(Exception e, PrintStream x) { MyS y = (MyS) x; e.printStackTrace(y); }
  void y(Exception e) { PrintWriter w = null; if (e != null) w = pw; e.printStackTrace(w); }
  void z(Exception e) { PrintWriter w; w = pw; w = fw; e.printStackTrace(w); }
  void aa(Exception e, java.util.List<Exception> l) { l.get(0).printStackTrace(pw); }
  void ab(Object e) { ((Exception) e).printStackTrace(pw); }
  void ac(Exception e, PrintWriter w) { for (int i = 0; i < 3; i++) { e.printStackTrace(w); w = fw; } }
}
