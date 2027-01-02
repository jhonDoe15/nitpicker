package p;
import java.sql.*;
public class Constants {
  static final String T = compute(); final String I = "tbl"; private String F = "a"; String[] A = { "a" }; enum E { A; public String toString(){return "a";} }
  void q1(Statement s, String p, int k, E e, Object o, Connection c) throws Exception {  s.execute("a='x' and b=" + p); }
  void q2(Statement s, String p, int k, E e, Object o, Connection c) throws Exception {  s.execute("a='x' and b='" + p); }
  void q3(Statement s, String p, int k, E e, Object o, Connection c) throws Exception {  s.execute("a, " + p); }
  void q4(Statement s, String p, int k, E e, Object o, Connection c) throws Exception {  s.execute(p + ", b"); }
  void q5(Statement s, String p, int k, E e, Object o, Connection c) throws Exception {  s.execute("a=\"" + p); }
  void q6(Statement s, String p, int k, E e, Object o, Connection c) throws Exception {  s.execute("a like '%" + p + "%'"); }
  void q7(Statement s, String p, int k, E e, Object o, Connection c) throws Exception {  s.execute("a='" + "x" + "' " + p); }
  void q8(Statement s, String p, int k, E e, Object o, Connection c) throws Exception { StringBuilder b = new StringBuilder(); b.append("a=").append('\'').append(p); s.execute(b.toString()); }
  void q9(Statement s, String p, int k, E e, Object o, Connection c) throws Exception {  s.execute(String.format("a='%s'", p)); }
  void qa(Statement s, String p, int k, E e, Object o, Connection c) throws Exception {  s.execute("a in (" + p + ")"); }
  void qb(Statement s, String p, int k, E e, Object o, Connection c) throws Exception {  s.execute(p + "'"); }
  void qc(Statement s, String p, int k, E e, Object o, Connection c) throws Exception {  s.execute("'" + p); }
  void qd(Statement s, String p, int k, E e, Object o, Connection c) throws Exception { String f = "a="; s.execute(f + "'"); }
  void c1(Statement s, String p, int k, E e, Object o, Connection c) throws Exception { String a = "x"; String q = "b" + a; s.execute(q); }
  void c2(Statement s, String p, int k, E e, Object o, Connection c) throws Exception { final String a = "x"; String q = "b" + a; s.execute(q); }
  void c3(Statement s, String p, int k, E e, Object o, Connection c) throws Exception {  s.execute("a" + T); }
  void c4(Statement s, String p, int k, E e, Object o, Connection c) throws Exception {  s.execute("a" + I); }
  void c5(Statement s, String p, int k, E e, Object o, Connection c) throws Exception {  s.execute("a" + F); }
  void c6(Statement s, String p, int k, E e, Object o, Connection c) throws Exception {  s.execute("a" + O.SF); }
  void c7(Statement s, String p, int k, E e, Object o, Connection c) throws Exception {  s.execute("a" + O.C); }
  void c8(Statement s, String p, int k, E e, Object o, Connection c) throws Exception {  s.execute("a" + new O().f); }
  void c9(Statement s, String p, int k, E e, Object o, Connection c) throws Exception {  s.execute(O.get()); }
  void d1(Statement s, String p, int k, E e, Object o, Connection c) throws Exception {  s.execute("a" + e.name()); }
  void d2(Statement s, String p, int k, E e, Object o, Connection c) throws Exception {  s.execute("a" + e.toString()); }
  void d3(Statement s, String p, int k, E e, Object o, Connection c) throws Exception {  s.execute("a" + e); }
  void d4(Statement s, String p, int k, E e, Object o, Connection c) throws Exception {  s.execute("a" + E.A); }
  void d5(Statement s, String p, int k, E e, Object o, Connection c) throws Exception {  s.execute("a" + Integer.toString(k)); }
  void d6(Statement s, String p, int k, E e, Object o, Connection c) throws Exception {  s.execute("a" + Integer.valueOf(k)); }
  void d7(Statement s, String p, int k, E e, Object o, Connection c) throws Exception {  s.execute("a" + Integer.parseInt(p)); }
  void d8(Statement s, String p, int k, E e, Object o, Connection c) throws Exception {  s.execute("a" + getClass().getSimpleName()); }
  void d9(Statement s, String p, int k, E e, Object o, Connection c) throws Exception {  s.execute("a" + Constants.class.getName()); }
  void e1(Statement s, String p, int k, E e, Object o, Connection c) throws Exception {  s.execute("a" + (k > 0 ? "b" : "c")); }
  void e2(Statement s, String p, int k, E e, Object o, Connection c) throws Exception { String q = "a"; if (k > 0) q += " b"; s.execute(q); }
  void e3(Statement s, String p, int k, E e, Object o, Connection c) throws Exception {  s.execute(A[0]); }
  void e4(Statement s, String p, int k, E e, Object o, Connection c) throws Exception {  s.execute("a" + System.getProperty("x")); }
  void e5(Statement s, String p, int k, E e, Object o, Connection c) throws Exception {  s.execute((String) o); }
  void e6(Statement s, String p, int k, E e, Object o, Connection c) throws Exception {  s.execute(o.toString()); }
  void e7(Statement s, String p, int k, E e, Object o, Connection c) throws Exception {  s.execute("""
      select
      """ + p); }
  void e8(Statement s, String p, int k, E e, Object o, Connection c) throws Exception { String q = null; q = "a" + p; q = "b"; s.execute(q); }
  void e9(Statement s, String p, int k, E e, Object o, Connection c) throws Exception { String q = "a" + p; if (q.isEmpty()) return; s.execute(q); }
  void f1(Statement s, String p, int k, E e, Object o, Connection c) throws Exception { String q = "a"; for (int i = 0; i < k; i++) q += " and x=1"; s.execute(q); }
  void f2(Statement s, String p, int k, E e, Object o, Connection c) throws Exception { StringBuilder b = new StringBuilder("a"); for (int i = 0; i < k; i++) b.append(",?"); s.execute(b.toString()); }
  void f3(Statement s, String p, int k, E e, Object o, Connection c) throws Exception {  s.execute("a" + k + "b"); }
  void f4(Statement s, String p, int k, E e, Object o, Connection c) throws Exception {  s.execute("a" + (long) k); }
  void f5(Statement s, String p, int k, E e, Object o, Connection c) throws Exception {  s.execute("a" + (p == null)); }
  void f6(Statement s, String p, int k, E e, Object o, Connection c) throws Exception {  s.execute("a" + o.hashCode()); }
  void f7(Statement s, String p, int k, E e, Object o, Connection c) throws Exception {  s.execute("a" + System.currentTimeMillis()); }
  void f8(Statement s, String p, int k, E e, Object o, Connection c) throws Exception {  s.execute("a" + p.length()); }
  void g1(Statement s, String p, int k, E e, Object o, Connection c) throws Exception { String q = "a" + p; run(s, q); }
  void run(Statement s, String q) throws Exception { s.execute(q); }
  private void run2(Statement s, String q) throws Exception { s.execute("x" + q); }
  void g2(Statement s, String p, int k, E e, Object o, Connection c) throws Exception { java.util.function.Supplier<Object> x = () -> { try { return s.execute("a" + p); } catch (Exception z) { return null; } }; }
  void j1(org.springframework.jdbc.core.JdbcTemplate t, String p) throws Exception { t.execute("a" + p); t.queryForList("a" + p); t.update("a" + p); t.batchUpdate("a" + p); t.queryForObject("a" + p, null); t.query("a" + p); t.queryForMap("a" + p); t.queryForRowSet("a" + p); }
  void j2(org.springframework.jdbc.core.JdbcOperations t, String p) throws Exception { t.execute("a" + p);
    t.queryForList("a" + p); }
  void h1(javax.persistence.EntityManager em, String p) throws Exception { em.createQuery("a" + p);
    em.createNativeQuery("a" + p); }
  void h2(org.hibernate.Session em, String p) throws Exception { em.createQuery("a" + p);
    em.createSQLQuery("a" + p); }
  void a1(android.database.sqlite.SQLiteDatabase d, String p) throws Exception { d.execSQL("a" + p);
    d.rawQuery("a" + p, null); }
  void jd(javax.jdo.PersistenceManager pm, String p) throws Exception { pm.newQuery("a" + p); }
  static String compute() { return "z"; }
}
