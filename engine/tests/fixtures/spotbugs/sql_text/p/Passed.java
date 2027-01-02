package p;
import java.sql.*;
public class Passed {
  void before(Statement s, String q) throws Exception { s.execute(q); }
  private void priv(Statement s, String q) throws Exception { s.execute(q); }
  static void stat(String q, Statement s) throws Exception { s.execute(q); }
  public void pub(Statement s, String q) throws Exception { s.execute(q); }
  PreparedStatement prep(Connection c, String q) throws Exception { return c.prepareStatement(q); }
  void reassigned(Statement s, String q) throws Exception { q = q.trim(); s.execute(q); }
  void a(Statement s, String p) throws Exception {
    before(s, "a" + p);
  }
  void b(Statement s, String p) throws Exception {
    priv(s, "a" + p);
  }
  void c(Statement s, String p) throws Exception {
    stat("a" + p, s);
  }
  void d(Statement s, String p) throws Exception {
    pub(s, "a" + p);
  }
  void e(Connection c, String p) throws Exception {
    prep(c, "a" + p);
  }
  void f(Statement s, String p) throws Exception {
    after(s, "a" + p);
  }
  void g(Statement s, String p) throws Exception {
    new Other().run(s, "a" + p);
  }
  void h(Statement s, String p) throws Exception {
    before(s, p);
  }
  void i(Statement s, String p) throws Exception {
    reassigned(s, "a" + p);
  }
  void after(Statement s, String q) throws Exception { s.execute(q); }
}
class Other { void run(Statement s, String q) throws Exception { s.execute(q); } }
