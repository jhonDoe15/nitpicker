import jakarta.servlet.http.HttpServlet;
class Web extends HttpServlet {
  ClassLoader loader() { return Web.class.getClassLoader(); }
  boolean same(Class<?> c) { return c.getClassLoader() != null; }
}
