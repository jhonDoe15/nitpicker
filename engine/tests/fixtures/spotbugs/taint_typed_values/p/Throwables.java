package p;
import java.util.*;
class C { org.slf4j.Logger l; My m; MyI mi; MyF mf; Exception e; java.sql.SQLException se; java.sql.BatchUpdateException be; My2 m2; SubDate sd; Num n; Big b; Fmt fm; javax.sql.rowset.RowSetWarning w; String s;
static class My extends RuntimeException { }
static class MyI extends RuntimeException implements Iterable<String> { public Iterator<String> iterator() { return null; } }
static class MyF extends RuntimeException { String f; public String f() { return f; } }
static class My2 extends My { }
static class SubDate extends Date { }
static class Num extends Number { public int intValue() { return 0; } public long longValue() { return 0; } public float floatValue() { return 0; } public double doubleValue() { return 0; } }
static class Big extends java.math.BigDecimal { Big() { super(1); } }
static class Fmt extends java.text.SimpleDateFormat { }
void a() { l.info("{}", m); }
void b() { l.info("{}", mi); }
void c() { l.info("{}", mf); }
void d() { l.info("{}", e); }
void e() { l.info("{}", se); }
void f() { l.info("{}", be); }
void g() { l.info("{}", m2); }
void h() { l.info("{}", sd); }
void i() { l.info("{}", n); }
void j() { l.info("{}", b); }
void k() { l.info("{}", fm); }
void m(My p) { l.info("{}", p); }
void n(Exception p) { l.info("{}", p); }
void o() { try { a(); } catch (RuntimeException x) { l.info("{}", x); } }
void o2() { try { a(); } catch (RuntimeException x) { l.info("{}", x.getMessage()); } }
void p() { l.info("{}", e.getMessage()); }
void q() { l.info("{}", e.toString()); }
void r() { l.info("{}", new My()); }
void t() { l.info("{}", new RuntimeException(s)); }
void u() { l.info("{}", new RuntimeException(s).getMessage()); }
void v(RuntimeException x) { l.info("{}", x.getCause()); }
void w(Object x) { l.info("{}", (RuntimeException) x); }
void x(java.util.concurrent.ExecutionException x) { l.info(s, x); }
void y() { l.info("a", e); }
void z(java.util.concurrent.ExecutionException x) { l.info("a", x); l.info("{}", x.getCause()); }
void aa(Object x) { l.info("{}", (My) x); }
void ab() { l.info("{}", s, e); }
void ac(Exception x) { l.info("a {}", 1, x); }
void ad() { l.info("{}", e.getStackTrace()); }
void ae() { Throwable t = e; while (t.getCause() != null) t = t.getCause(); l.info("{}", t); }
}
