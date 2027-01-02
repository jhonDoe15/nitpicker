package p;
import javax.servlet.http.*;
import java.io.*;
public class Flow {
  String f, g; static String sf; String[] arr;
  void a1(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String a = q.getParameter("p"); String t = a; r.getWriter().print(t); }
  void a2(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = q.getParameter("p"); t = t.trim(); r.getWriter().print(t); }
  void a3(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = q.getParameter("p"); t = "x"; r.getWriter().print(t); }
  void a4(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = "x"; if (k > 0) t = q.getParameter("p"); r.getWriter().print(t); }
  void a5(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = q.getParameter("p"); if (k > 0) t = "x"; r.getWriter().print(t); }
  void a6(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = q.getParameter("p"); if (t == null) t = ""; r.getWriter().print(t); }
  void a7(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = q.getParameter("p"); if (t == null) return; r.getWriter().print(t); }
  void a8(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = q.getParameter("p"); if (t.length() > 3) return; r.getWriter().print(t); }
  void a9(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = q.getParameter("p"); s.length(); log(t); r.getWriter().print(t); }
  void b1(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = "a" + q.getParameter("p") + "b"; r.getWriter().print(t); }
  void b2(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = new StringBuilder().append(q.getParameter("p")).toString(); r.getWriter().print(t); }
  void b3(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { StringBuilder b = new StringBuilder(); b.append(q.getParameter("p")); String t = b.toString(); r.getWriter().print(t); }
  void b4(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = String.format("%s", q.getParameter("p")); r.getWriter().print(t); }
  void b5(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = String.valueOf(q.getParameter("p")); r.getWriter().print(t); }
  void b6(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = q.getParameter("p").toString(); r.getWriter().print(t); }
  void b7(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = id(q.getParameter("p")); r.getWriter().print(t); }
  void b8(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = q.getParameter("p").substring(1); r.getWriter().print(t); }
  void b9(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = q.getParameter("p").toLowerCase(); r.getWriter().print(t); }
  void c1(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = (String) (Object) q.getParameter("p"); r.getWriter().print(t); }
  void c2(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = s + q.getParameter("p"); r.getWriter().print(t); }
  void c3(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = q.getParameter("p").concat("x"); r.getWriter().print(t); }
  void c4(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = String.join(",", q.getParameter("p")); r.getWriter().print(t); }
  void c5(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String[] x = { q.getParameter("p") }; String t = x[0]; r.getWriter().print(t); }
  void c6(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { f = q.getParameter("p"); String t = f; r.getWriter().print(t); }
  void c7(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { f = q.getParameter("p"); String t = g; r.getWriter().print(t); }
  void c8(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { sf = q.getParameter("p"); String t = sf; r.getWriter().print(t); }
  void c9(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = q.getParameter(s); r.getWriter().print(t); }
  void d1(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = q.getParameterValues("p")[0]; r.getWriter().print(t); }
  void d2(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = (String) q.getParameterMap().get("p"); r.getWriter().print(t); }
  void d3(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = q.getRemoteHost(); r.getWriter().print(t); }
  void d4(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { javax.servlet.ServletRequest sr = q; String t = sr.getParameter("p"); r.getWriter().print(t); }
  void d5(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = "x"; for (int i = 0; i < k; i++) { t = t + q.getParameter("p"); } r.getWriter().print(t); }
  void d6(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = "x"; for (int i = 0; i < k; i++) { t = q.getParameter("p"); } r.getWriter().print(t); }
  void d7(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = k > 0 ? q.getParameter("p") : ""; r.getWriter().print(t); }
  void d8(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t; try { t = q.getParameter("p"); } catch (Exception e) { t = ""; } r.getWriter().print(t); }
  void d9(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = java.util.Objects.requireNonNull(q.getParameter("p")); r.getWriter().print(t); }
  void e1(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = java.net.URLEncoder.encode(q.getParameter("p"), "UTF-8"); r.getWriter().print(t); }
  void e2(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = q.getParameter("p").replaceAll("<", "&lt;"); r.getWriter().print(t); }
  void e3(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = q.getParameter("a") + q.getParameter("b"); r.getWriter().print(t); }
  void e4(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = q.getHeader("h").trim(); r.getWriter().print(t); }
  void e5(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = q.getParameter("p").intern(); r.getWriter().print(t); }
  void e6(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = new String(q.getParameter("p")); r.getWriter().print(t); }
  void e7(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = q.getParameter("p"); r.setContentType("text/plain"); r.getWriter().print(t); }
  void e8(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { w.print(q.getParameter("p")); }
  void e9(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { PrintWriter x = new PrintWriter(System.out); x.print(q.getParameter("p")); }
  void f1(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { Writer x = r.getWriter(); x.write(q.getParameter("p")); }
  void f2(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { r.getWriter().write(q.getParameter("p"), 0, 3); }
  void f3(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { r.getWriter().print((Object)q.getParameter("p")); }
  void f4(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { r.getWriter().print(q.getParameter("p").toCharArray()); }
  void f5(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { StringWriter x = new StringWriter(); x.write(q.getParameter("p")); }
  void f6(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { r.getWriter().format("%s", q.getParameter("p")); }
  void f7(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { new PrintWriter(r.getOutputStream()).println(q.getParameter("p")); }
  void f8(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = q.getParameter("p"); String u = "x"; r.getWriter().print(u); r.getWriter().print(t); }
  void f9(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = q.getParameter("p"); r.setHeader("a", t); r.sendError(1, t); r.addCookie(new Cookie("a", t)); new File(t); r.getWriter().print(t); }
  void g1(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { r.getWriter().println("<b>" + q.getHeader("h") + "</b>"); }
  void g2(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { r.sendError(1, "x" + q.getParameter("p")); }
  void g3(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { r.setHeader("a", "x" + q.getParameter("p")); }
  void g4(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { r.addCookie(new Cookie("a", "x" + q.getParameter("p"))); }
  void g5(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { new File("x" + q.getHeader("h")); }
  void g6(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { r.setHeader("a", q.getHeader("h")); r.sendRedirect(q.getHeader("h")); r.sendError(1,q.getHeader("h")); r.addCookie(new Cookie("a", q.getHeader("h"))); }
  void g7(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { r.setContentType(q.getParameter("p")); }
  void g8(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { r.sendRedirect("/x?" + q.getParameter("p")); }
  static String id(String x) { return x; }  static void log(String x) {}
  Runnable lam(HttpServletRequest q, PrintWriter w) { String t = q.getParameter("p"); return () -> w.print(t); }
}
