package p;
import java.util.*;
class B { org.slf4j.Logger l; Long f; static Long sf; final Long ff = null; static final Long SF = Long.valueOf(3); Long[] arr; long[] prim; String str; java.sql.ResultSet rs; javax.servlet.http.HttpServletRequest q;
static Long id(Long x) { return x; }
static Long idf(B x) { return x.f; }
static Long lib(Map<String, Long> m) { return m.get("a"); }
void a(Long p) { l.info("{}", id(p)); }
void b(B p) { l.info("{}", idf(p)); }
void c(Map<String, Long> p) { l.info("{}", lib(p)); }
void d(Object p) { l.info("{}", (Long) p); }
void e() { l.info("{}", arr[0]); }
void f() { l.info("{}", prim[0]); }
void g() { l.info("{}", sf); }
void h() { l.info("{}", ff); }
void i() { l.info("{}", SF); }
void j(Iterable<Long> p) { for (Long x : p) l.info("{}", x); }
void k(Map<String, Long> p) { l.info("{}", p.getOrDefault("a", 1L)); }
void m(Optional<Long> p) { l.info("{}", p.get()); }
void n() { l.info("{}", Integer.valueOf(str)); }
void o() { l.info("{}", this.f); }
void r(java.util.function.Supplier<Long> p) { l.info("{}", p.get()); }
void s() { Long v = f; v = null; l.info("{}", v); }
void t(Long p) { long v = p; l.info("{}", v); }
void u(boolean z, Long p) { l.info("{}", z ? f : p); }
void w(Date p) { l.info("{}", p.getTime()); l.info("{}", p.toString()); }
Date dt; void x() { l.info("{}", dt.toString()); l.info(dt + ""); }
void y() { l.info("{}", f.toString()); }
void z() { l.info(String.valueOf(f)); }

static java.text.SimpleDateFormat mk(String p) { return new java.text.SimpleDateFormat(p); }
void aa() { l.info("{}", mk(q.getParameter("a"))); }
void ab() { l.info("{}", new java.text.SimpleDateFormat(q.getParameter("a"))); }
void ac() { l.info("{}", (Long) (Object) q.getParameter("a")); }
void ad(List<Long> p) { Long v = p.get(0); l.info("{}", v); }
void ae(List<Long> p) { long v = p.get(0); l.info("{}", v); }
void af() { Long v = arr[0]; l.info("{}", v); }
void ag() { for (Long v : arr) l.info("{}", v); }
void ah(Long p) { l.info("{}", (Long) p); }
void ai(Date p) { l.info("{}", (java.util.Date) p); }
void aj(Date p) { l.info("{}", p.getTime()); }
void ak(Date p) { l.info("{}", p.toString()); }
void al(Object p) { l.info("{}", (java.sql.Date) p); }
void am(Object p) { l.info("{}", (String) p); }
void an(Object p) { l.info("{}", (Character) p); }
void ap(Object p) { if (p instanceof Long v) l.info("{}", v); }
void aq(Object p) { Long v = (Long) p; l.info("{}", v); }
void ar(B p) { l.info("{}", p.f); }
void as() { f = null; l.info("{}", f); }
void at(List<Long> p) { l.info("{}", p.get(0).toString()); }
void au(Date p) { l.info("{}", p.toInstant()); }
void av() { l.info("{}", new Date().toString()); }
void aw(Long p) { l.info("{}", p.toString()); }
void ax(java.time.Instant p) { l.info("{}", p.toString()); }
void ay(java.math.BigDecimal p) { l.info("{}", p.toString()); }
}
