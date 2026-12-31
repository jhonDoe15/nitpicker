package p;
import javax.servlet.*;
import javax.servlet.http.HttpServletRequest;
public class Paths {
  void a(HttpServletRequest q, ServletResponse s) { q.getRequestDispatcher("/WEB-INF/" + q.getParameter("x")).forward(q, s); }
  void b(HttpServletRequest q, ServletResponse s) { q.getRequestDispatcher(q.getParameter("x") + ".jsp").forward(q, s); }
  void c(HttpServletRequest q, ServletResponse s) { String t = "/a" + q.getParameter("x"); q.getRequestDispatcher(t).forward(q, s); }
  void d(HttpServletRequest q, ServletResponse s) { String t = q.getParameter("x").trim(); q.getRequestDispatcher(t).forward(q, s); }
  void e(HttpServletRequest q, ServletResponse s, ServletContext c) { c.getRequestDispatcher(q.getParameter("x")).forward(q, s); }
  void g(HttpServletRequest q, ServletResponse s) { RequestDispatcher d = q.getRequestDispatcher(q.getParameter("x")); d.forward(q, s); d.forward(q, s); }
  void h(HttpServletRequest q, ServletResponse s) { disp(q, q.getParameter("x")).forward(q, s); }
  RequestDispatcher disp(HttpServletRequest q, String p) { return q.getRequestDispatcher(p); }
  void i(HttpServletRequest q, ServletResponse s) { helper(q, s, q.getRequestDispatcher(q.getParameter("x"))); }
  void helper(HttpServletRequest q, ServletResponse s, RequestDispatcher d) { d.include(q, s); }
}
