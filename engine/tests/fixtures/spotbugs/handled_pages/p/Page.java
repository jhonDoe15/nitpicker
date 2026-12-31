package p;
import javax.servlet.jsp.JspWriter;
public class Page extends org.apache.jasper.runtime.HttpJspBase {
  void a(JspWriter o, String u) throws Exception { o.print(u); }
  void b(JspWriter o, Object u) throws Exception { o.print(u); }
  void c(JspWriter o, char[] u) throws Exception { o.print(u); }
  void d(JspWriter o, int u) throws Exception { o.print(u); o.print((char) u); }
  void e(JspWriter o, String u) throws Exception { o.println(u); }
  void f(JspWriter o, Object u, char[] c) throws Exception { o.println(u); o.println(c); }
  void g(JspWriter o, String u) throws Exception { o.write(u); }
  void h(JspWriter o, String u, char[] c) throws Exception { o.write(u, 0, 1); o.write(c); o.write(c, 0, 1); }
  void i(JspWriter o, String u) throws Exception { o.append(u); }
  void j(JspWriter o, javax.servlet.http.HttpServletRequest r) throws Exception { o.print(r.getParameter("p")); o.print("x" + r.getParameter("p")); o.print(org.apache.commons.lang3.StringEscapeUtils.escapeHtml4(r.getParameter("p"))); }
  void k(javax.servlet.ServletResponse r, javax.servlet.http.HttpServletRequest q) throws Exception {
    r.getWriter().print(q.getParameter("p"));
  }
}
