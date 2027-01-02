package p;
import javax.servlet.http.*;
import java.io.*;
public class Merges {
  String f, g; static String sf; String[] arr; final String k0 = "";
  void a1(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = q.getParameter("p"); if (k > 0) t = ""; r.getWriter().print(t); }
  void a2(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = k > 0 ? q.getParameter("p") : "x"; r.getWriter().print(t); }
  void a3(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = q.getParameter("p"); if (k > 0) t = s; r.getWriter().print(t); }
  void a4(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = k > 0 ? s : q.getParameter("p"); r.getWriter().print(t); }
  void a5(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = k > 0 ? "x" : q.getParameter("p"); r.getWriter().print(t); }
  void a6(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = k > 0 ? "" : q.getParameter("p"); r.getWriter().print(t); }
  void a7(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = "x"; if (k > 0) t = q.getParameter("p"); else t = "y"; r.getWriter().print(t); }
  void a8(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = q.getParameter("p"); switch (k) { case 1: t = "q"; break; default: } r.getWriter().print(t); }
  void a9(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = q.getParameter("p"); while (k > 0) { k--; } r.getWriter().print(t); }
  void b1(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = "x"; while (k > 0) { k--; t = q.getParameter("p"); } r.getWriter().print(t); }
  void b2(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = q.getParameter("p"); if (k > 0) { log("a"); } r.getWriter().print(t); }
  void b3(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = q.getParameter("p"); if (k > 0) { t = t + "a"; } r.getWriter().print(t); }
  void b4(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = q.getParameter("p"); t += "a"; r.getWriter().print(t); }
  void b5(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = "a" + q.getParameter("p").trim(); r.getWriter().print(t); }
  void b6(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = q.getParameter("p").trim() + q.getParameter("p"); r.getWriter().print(t); }
  void b7(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { StringBuilder x = new StringBuilder(q.getParameter("p")); String t = x.toString(); r.getWriter().print(t); }
  void b8(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { StringBuilder x = new StringBuilder(); x.append("a"); x.append(q.getParameter("p")); x.append("b"); String t = x.toString(); r.getWriter().print(t); }
  void b9(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = q.getParameter("p"); String u = t; t = "z"; r.getWriter().print(u); }
  void c1(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = q.getParameter("p"); s = t; r.getWriter().print(s); }
  void c2(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { f = q.getParameter("p"); }
  void c3(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { r.getWriter().print(f); }
  void c4(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { sf = q.getParameter("p"); }
  void c5(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { r.getWriter().print(sf); }
  void c6(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { this.f = q.getParameter("p"); log("x"); this.f = ""; r.getWriter().print(this.f); }
  void c7(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { this.f = q.getParameter("p"); log("x"); r.getWriter().print(f); }
  void c8(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = q.getQueryString(); r.getWriter().print(t); }
  void c9(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = q.getHeader("Host"); r.getWriter().print(t); }
  void d1(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = q.getHeader("Referer"); r.getWriter().print(t); }
  void d2(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String[] x = new String[1]; x[0] = q.getParameter("p"); String t = x[0]; r.getWriter().print(t); }
  void d3(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = q.getParameter("p").toUpperCase().trim(); r.getWriter().print(t); }
  void d4(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = q.getParameter("p").trim().trim(); r.getWriter().print(t); }
  void d5(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = String.valueOf((Object) q.getParameter("p")); r.getWriter().print(t); }
  void d6(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { String t = q.getParameter("p").strip(); r.getWriter().print(t); }
  void d7(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { CharSequence t = q.getParameter("p"); r.getWriter().print(t); }
  void d8(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { Object t = q.getParameter("p"); r.getWriter().print(t); }
  void d9(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { r.getWriter().print(new StringBuilder(q.getParameter("p"))); }
  void e1(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { r.getWriter().print(new StringBuffer().append(q.getParameter("p"))); }
  void e3(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { r.getWriter().append(q.getParameter("p")).append(q.getParameter("p")); }
  void e4(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { r.getWriter().println((Object) q.getParameter("p")); }
  void e5(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { r.getWriter().write(q.getParameter("p") + "a"); }
  void e6(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { new File(q.getParameter("p").trim()); }
  void e7(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { new File(q.getParameter("a") + File.separator + "x"); }
  void e8(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { new File(new File("x"), q.getParameter("p")); }
  void e9(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { f = q.getParameter("p"); new File(f); }
  void f1(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { new File(q.getParameter("p"), q.getParameter("p")); }
  void f2(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { new File("a", q.getParameter("p") + "x"); }
  void f3(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { new File(q.getParameter("p") + "x", "y"); }
  void f4(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { java.nio.file.Paths.get("a", q.getParameter("p")); }
  void f5(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { java.nio.file.Path.of(q.getParameter("p")); }
  void f6(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { new FileInputStream(new File(q.getParameter("p"))); }
  void f7(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { new FileWriter(q.getParameter("p"), true);  }
  void f8(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { new FileOutputStream(q.getParameter("p"), true); }
  void f9(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { new PrintWriter(q.getParameter("p"), "UTF-8"); }
  void g1(HttpServletRequest q, HttpServletResponse r, String s, int k, PrintWriter w, Object ob) throws Exception { new FileReader(q.getHeader("x")); }
  void h1(HttpServletRequest q, HttpServletResponse r) throws Exception {
    String t = q.getParameter("p");
    r.getWriter().print(t);
    r.getWriter().print(t);
    r.sendError(1, t);
  }
  void h2(HttpServletRequest q, HttpServletResponse r) throws Exception {
    String t = q.getParameter("p");
    q.getParameter("z");
    r.getWriter().print("x");
    r.getWriter().print(t);
    new File(t);
    new File(t);
    r.setHeader("a", t);
    r.setHeader("a", t);
  }
  static String id(String x) { return x; }  static void log(String x) {}
}
