package p;
import java.io.*; import java.util.*;
class A { PrintStream ps; PrintWriter pw; Exception ex; static class My extends Exception { } static class Ov extends Exception { public void printStackTrace(PrintWriter w) { } }
void a(Exception e) { e.printStackTrace(ps); }
void b(Exception e) { e.printStackTrace(pw); }
void c(Exception e) { e.printStackTrace(); }
void d(Exception e) { e.printStackTrace(System.out); }
void e(Exception e) { e.printStackTrace(System.err); }
void f(Exception e) { StringWriter sw = new StringWriter(); e.printStackTrace(new PrintWriter(sw)); }
void g(Exception e) { StringWriter sw = new StringWriter(); PrintWriter w = new PrintWriter(sw); e.printStackTrace(w); }
void h(My e) { e.printStackTrace(pw); }
void i(Ov e) { e.printStackTrace(pw); }
void j(Throwable e) { e.printStackTrace(pw); }
void k(Error e) { e.printStackTrace(pw); }
void l(IOException e) { e.printStackTrace(pw); }
void m() { try { d(new Exception()); } catch (RuntimeException e) { e.printStackTrace(pw); } }
void n() { ex.printStackTrace(ps); }
void o(Exception e) { ByteArrayOutputStream b = new ByteArrayOutputStream(); e.printStackTrace(new PrintStream(b)); }
void p(Exception e, PrintWriter w) { e.printStackTrace(w); }
void q(List<Exception> l) { l.forEach(e -> e.printStackTrace(pw)); }
void r(List<Exception> l) { l.forEach(Exception::printStackTrace); }
void s(Exception e) { pw.println(e); }
void t(Exception e) { pw.println(e.getMessage()); }
void u(java.sql.SQLException e) { e.printStackTrace(pw); }
void v(Ov e) { e.printStackTrace(ps); }
static class S2 extends Exception { public void printStackTrace(PrintWriter w) { super.printStackTrace(w); } public void printStackTrace(PrintStream w) { super.printStackTrace(w); } void x(PrintWriter w) { printStackTrace(w); this.printStackTrace(w); } }
void w(Exception e) { new PrintWriter(new StringWriter()) { void z() { e.printStackTrace(this); } }; }
void x(Exception e) {
 e.
 printStackTrace(
 pw
 );
}
}
