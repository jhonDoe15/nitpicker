package p;
import java.util.*; import javax.servlet.http.*;
class C { static org.slf4j.Logger l; static String u = lib(); static String b = ""; static String n; String inst; static native String lib(); static native void foo(); static int cnt;
void a() { b = lib(); foo(); l.info(b); }
void b() { b = lib(); own(); l.info(b); }
void own() { cnt++; }
void c() { u = "a"; l.info(u); }
void d(boolean z) { if (z) u = "a"; l.info(u); }
void e(boolean z) { if (z) b = lib(); l.info(b); }
void f() { u = "a"; foo(); l.info(u); }
void g() { inst = "a"; l.info(inst); }
void h() { n = "a"; l.info(n); }
void i() { l.info(n); }
void j() { C.b = lib(); l.info(b); }
void k() { b = lib(); l.info(C.b); }
void m() { b += lib(); l.info(b); }
void o() { b = lib(); String x = b; l.info(x); }
void p() { b = lib(); b = "a"; l.info(b); }
void q() { this.inst = "a"; l.info(this.inst); }
void r(HttpServletRequest q) { b = q.getParameter("a"); l.info(b); }
void s() { l.info(b); }
void u() { D.x = lib(); l.info(D.x); }
void v() { D.y = "a"; l.info(D.y); }
}
class D { static String x = "a"; static String y; }
class F { static org.slf4j.Logger l; 
void a(HttpServletRequest q) { StringBuilder s = new StringBuilder(); s.append(q.getParameter("a").charAt(0)); l.info(s.toString()); }
void b(HttpServletRequest q) { char c = q.getParameter("a").charAt(0); l.info("{}", c); }
void c(HttpServletRequest q) { l.info(String.valueOf(q.getParameter("a").charAt(0))); }
void d(char q) { l.info(String.valueOf(q)); }
void e(char q) { l.info(Character.toString(q)); }
void f(HttpServletRequest q) { StringBuilder s = new StringBuilder(); s.append(q.getParameter("a").toCharArray()); l.info(s.toString()); }
void g(HttpServletRequest q) { StringBuilder s = new StringBuilder(); s.append(q.getParameter("a").toCharArray()[0]); l.info(s.toString()); }
void h(HttpServletRequest q) { StringBuilder s = new StringBuilder(); s.append(q.getParameter("a").length()); l.info(s.toString()); }
void i(HttpServletRequest q) { StringBuffer s = new StringBuffer(); s.append(q.getParameter("a").charAt(0)); l.info(s.toString()); }
void j(HttpServletRequest q) { StringBuilder s = new StringBuilder(); s.insert(0, q.getParameter("a").charAt(0)); l.info(s.toString()); }
void k(HttpServletRequest q) { StringBuilder s = new StringBuilder(); s.append(Character.valueOf(q.getParameter("a").charAt(0))); l.info(s.toString()); }
void m(char q) { l.info(Character.valueOf(q).toString()); }
void n(char q) { l.info("" + q); }
void o(char q) { l.info(new String(new char[] {q})); }
void p(char q) { l.info(Character.getName(q)); }
}
