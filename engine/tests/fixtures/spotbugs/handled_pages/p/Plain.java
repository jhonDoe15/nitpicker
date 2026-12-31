package p;
public class Plain {
  void k(javax.servlet.ServletResponse r, javax.servlet.http.HttpServletRequest q) throws Exception {
    r.getWriter().print(q.getParameter("p"));
  }
}
