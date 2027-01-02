package p;
import javax.servlet.http.*;
import java.io.*;
public class ContentType {
  void d(HttpServletRequest q, HttpServletResponse r, int k) throws Exception { r.setContentType("text/plain"); r.getWriter().print(q.getParameter("p")); }
  void l(HttpServletRequest q, HttpServletResponse r, int k) throws Exception { r.setContentType("text/plain"); String t = q.getParameter("p"); r.getWriter().print(t); }
  void l2(HttpServletRequest q, HttpServletResponse r, int k) throws Exception { String t = q.getParameter("p"); r.setContentType("text/plain"); r.getWriter().print(t); }
  void w(HttpServletRequest q, HttpServletResponse r, int k) throws Exception { r.setContentType("text/plain"); PrintWriter w = r.getWriter(); w.print(q.getParameter("p")); }
  void w2(HttpServletRequest q, HttpServletResponse r, int k) throws Exception { PrintWriter w = r.getWriter(); w.print(q.getParameter("p")); }
  void w3(HttpServletRequest q, HttpServletResponse r, int k) throws Exception { PrintWriter w = r.getWriter(); w.println(q.getParameter("p")); }
  void ln(HttpServletRequest q, HttpServletResponse r, int k) throws Exception { r.setContentType("text/plain"); r.getWriter().println(q.getParameter("p")); }
  void br(HttpServletRequest q, HttpServletResponse r, int k) throws Exception { if (k > 0) r.setStatus(1, "x"); r.getWriter().print(q.getParameter("p")); }
  void br2(HttpServletRequest q, HttpServletResponse r, int k) throws Exception { if (k > 0) k++; r.getWriter().print(q.getParameter("p")); }
  void br3(HttpServletRequest q, HttpServletResponse r, int k) throws Exception { if (k > 0) r.setContentType("a"); r.getWriter().print(q.getParameter("p")); }
  void h(HttpServletRequest q, HttpServletResponse r, int k) throws Exception { r.setContentType("text/plain"); String t = q.getHeader("x"); r.getWriter().print(t); }
  void x(HttpServletRequest q, HttpServletResponse r, int k) throws Exception { r.setContentType("text/html"); String t = q.getParameter("p"); r.getWriter().print(t); }
  void e(HttpServletRequest q, HttpServletResponse r, int k) throws Exception { r.setContentType("text/plain"); String t = q.getParameter("p"); r.sendError(1, t); r.addHeader("a", t); }
  void j(HttpServletRequest q, HttpServletResponse r, int k) throws Exception { r.setContentType("application/json"); String t = q.getParameter("p"); r.getWriter().print(t); }
  void j2(HttpServletRequest q, HttpServletResponse r, int k) throws Exception { r.setContentType("text/plain"); String t = q.getParameter("p"); r.getWriter().write(t); }
}
