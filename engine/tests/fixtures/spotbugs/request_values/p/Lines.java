package p;
import javax.servlet.http.*;
import java.io.*;
public class Lines {
  String f;
  void set(HttpServletRequest q) {
    f = q
        .getParameter("p");
  }
  void a(HttpServletResponse r) throws Exception {
    String t =
        f;
    r.getWriter()
        .print(t);
    new File(
        t);
  }
  void b(HttpServletRequest q, HttpServletResponse r, int k) throws Exception {
    String t = q.getParameter("p");
    String u = t
        .trim();
    String v = "x"
        + t;
    r.getWriter()
        .print(u);
    r.getWriter()
        .print(v);
    new File(u);
    new File(v);
  }
  void c(HttpServletRequest q, HttpServletResponse r, int k) throws Exception {
    String t = k > 0
        ? q.getParameter("a")
        : q.getParameter("b");
    r.getWriter().print(t);
    String u = "";
    if (k > 1) {
      u = q.getParameter("c");
    }
    r.sendError(1,
        u);
  }
  void d(HttpServletRequest q, HttpServletResponse r, String s) throws Exception {
    StringBuilder x = new StringBuilder();
    x.append(q.getParameter("a"));
    x.append(q.getHeader("b"));
    x.append(s);
    r.getWriter().print(x.toString());
    String t = q.getParameter("c") + q.getParameter("d");
    r.addHeader("a", t);
    r.getWriter()
        .println(q
        .getParameter("e"));
    f = "";
    r.sendRedirect(f);
  }
}
