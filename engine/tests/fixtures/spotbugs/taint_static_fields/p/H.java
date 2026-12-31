package p;
import javax.servlet.http.*;
class H { static org.slf4j.Logger l; static native char ch(); char fc; static native String str();
void a(char u) { StringBuilder s = new StringBuilder(); s.append(u); l.info(s.toString()); }
void b(char u) { l.info(new StringBuilder("a").append(u).toString()); }
void c() { l.info(new StringBuilder("a").append(ch()).toString()); }
void d(String x) { l.info(new StringBuilder("a").append(x.charAt(0)).toString()); }
void e() { l.info(new StringBuilder("a").append(fc).toString()); }
void f(char u) { char v = u; l.info(new StringBuilder("a").append(v).toString()); }
void g(char[] u) { l.info(new StringBuilder("a").append(u[0]).toString()); }
void h(HttpServletRequest q) { l.info(new StringBuilder("a").append(q.getParameter("a").charAt(0)).toString()); }
void i(int u) { l.info(new StringBuilder("a").append((char) u).toString()); }
void j(char u) { l.info(new StringBuilder("a").append((char) (u + 1)).toString()); }
void k(char u) { l.info(new StringBuffer("a").append(u).toString()); }
void m(HttpServletRequest q) { char c = q.getParameter("a").charAt(0); l.info(new StringBuilder("a").append(c).toString()); }
void n(HttpServletRequest q) { StringBuilder s = new StringBuilder(); for (char c : q.getParameter("a").toCharArray()) s.append(c); l.info(s.toString()); }
void o(HttpServletRequest q) { char c = q.getParameter("a").charAt(0); l.info(String.valueOf(c)); }
void p(String q) { l.info("a" + q.charAt(0)); }
void q() { l.info("a" + ch()); }
void r(char u) { l.info("a" + u); }
void s() { l.info(String.valueOf(ch())); }
void t(char[] u) { l.info(String.valueOf(u[0])); }
void u() { l.info(String.valueOf(fc)); }
void v(char u) { u = 'a'; l.info(new StringBuilder("a").append(u).toString()); }
void w(char u) { char c = u == 'a' ? 'b' : u; l.info(new StringBuilder("a").append(c).toString()); }
}
