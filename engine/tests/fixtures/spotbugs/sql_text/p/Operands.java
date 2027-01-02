package p;
import java.sql.*;
public class Operands {
  static final String C = "a"; static String SF = "x"; String f = "y"; enum E { A }
  void lit(Connection c, Statement s, String p, int k, E e, Object o) throws Exception {  s.execute("select"); }
  void param(Connection c, Statement s, String p, int k, E e, Object o) throws Exception {  s.execute(p); }
  void cat(Connection c, Statement s, String p, int k, E e, Object o) throws Exception {  s.execute("select " + p); }
  void catq(Connection c, Statement s, String p, int k, E e, Object o) throws Exception {  s.execute("select '" + p + "'"); }
  void cateq(Connection c, Statement s, String p, int k, E e, Object o) throws Exception {  s.execute("select a = " + p); }
  void catint(Connection c, Statement s, String p, int k, E e, Object o) throws Exception {  s.execute("select " + k); }
  void catenum(Connection c, Statement s, String p, int k, E e, Object o) throws Exception {  s.execute("select " + e); }
  void catobj(Connection c, Statement s, String p, int k, E e, Object o) throws Exception {  s.execute("select " + o); }
  void field(Connection c, Statement s, String p, int k, E e, Object o) throws Exception {  s.execute(f); }
  void sfield(Connection c, Statement s, String p, int k, E e, Object o) throws Exception {  s.execute(SF); }
  void cfield(Connection c, Statement s, String p, int k, E e, Object o) throws Exception {  s.execute(C + "b"); }
  void catf(Connection c, Statement s, String p, int k, E e, Object o) throws Exception {  s.execute("select " + f); }
  void catsf(Connection c, Statement s, String p, int k, E e, Object o) throws Exception {  s.execute("select " + SF); }
  void call(Connection c, Statement s, String p, int k, E e, Object o) throws Exception {  s.execute(get()); }
  void catcall(Connection c, Statement s, String p, int k, E e, Object o) throws Exception {  s.execute("select " + get()); }
  void loc(Connection c, Statement s, String p, int k, E e, Object o) throws Exception { String q = "select " + p; s.execute(q); }
  void loc2(Connection c, Statement s, String p, int k, E e, Object o) throws Exception { String q = p; s.execute(q); }
  void lit2(Connection c, Statement s, String p, int k, E e, Object o) throws Exception { String q = "a"; if (k > 0) q = "b"; s.execute(q); }
  void cond(Connection c, Statement s, String p, int k, E e, Object o) throws Exception {  s.execute(k > 0 ? "a" : "b"); }
  void condp(Connection c, Statement s, String p, int k, E e, Object o) throws Exception {  s.execute(k > 0 ? "a" : p); }
  void sb(Connection c, Statement s, String p, int k, E e, Object o) throws Exception {  s.execute(new StringBuilder("a").append(p).toString()); }
  void sbl(Connection c, Statement s, String p, int k, E e, Object o) throws Exception { StringBuilder b = new StringBuilder("a"); b.append(p); s.execute(b.toString()); }
  void sbc(Connection c, Statement s, String p, int k, E e, Object o) throws Exception { StringBuilder b = new StringBuilder("a"); b.append("z"); s.execute(b.toString()); }
  void fmt(Connection c, Statement s, String p, int k, E e, Object o) throws Exception {  s.execute(String.format("a %s", p)); }
  void concat(Connection c, Statement s, String p, int k, E e, Object o) throws Exception {  s.execute("a".concat(p)); }
  void join(Connection c, Statement s, String p, int k, E e, Object o) throws Exception {  s.execute(String.join(",", p)); }
  void trim(Connection c, Statement s, String p, int k, E e, Object o) throws Exception {  s.execute(p.trim()); }
  void cattrim(Connection c, Statement s, String p, int k, E e, Object o) throws Exception {  s.execute("a" + p.trim()); }
  void valueOf(Connection c, Statement s, String p, int k, E e, Object o) throws Exception {  s.execute(String.valueOf(k)); }
  void catloop(Connection c, Statement s, String p, int k, E e, Object o) throws Exception { String q = "a"; for (int i = 0; i < k; i++) q = q + "?,"; s.execute(q); }
  void plus(Connection c, Statement s, String p, int k, E e, Object o) throws Exception { String q = "a"; q += p; s.execute(q); }
  void quoteonly(Connection c, Statement s, String p, int k, E e, Object o) throws Exception {  s.execute("select '" + k + "'"); }
  void two(Connection c, Statement s, String p, int k, E e, Object o) throws Exception {  s.execute(p + p); }
  void suffix(Connection c, Statement s, String p, int k, E e, Object o) throws Exception {  s.execute(p + " x"); }
  void arr(Connection c, Statement s, String p, int k, E e, Object o) throws Exception { String[] x = { "a" }; s.execute(x[0]); }
  void arrcat(Connection c, Statement s, String p, int k, E e, Object o) throws Exception { String[] x = { "a" }; s.execute("a" + x[0]); }
  void pp(Connection c, Statement s, String p, int k, E e, Object o) throws Exception {  c.prepareStatement(p); }
  void pcat(Connection c, Statement s, String p, int k, E e, Object o) throws Exception {  c.prepareStatement("select " + p); }
  void pcatq(Connection c, Statement s, String p, int k, E e, Object o) throws Exception {  c.prepareStatement("a = '" + p + "'"); }
  void pfield(Connection c, Statement s, String p, int k, E e, Object o) throws Exception {  c.prepareStatement(f); }
  void pcatint(Connection c, Statement s, String p, int k, E e, Object o) throws Exception {  c.prepareStatement("a " + k); }
  void plit(Connection c, Statement s, String p, int k, E e, Object o) throws Exception {  c.prepareStatement("a"); }
  void pcall(Connection c, Statement s, String p, int k, E e, Object o) throws Exception {  c.prepareStatement(get()); }
  void pcatsf(Connection c, Statement s, String p, int k, E e, Object o) throws Exception {  c.prepareStatement("a " + SF); }
  void q(Connection c, Statement s, String p, int k, E e, Object o) throws Exception { s.executeQuery("a" + p); }
  void u(Connection c, Statement s, String p, int k, E e, Object o) throws Exception { s.executeUpdate("a" + p); }
  void ab(Connection c, Statement s, String p, int k, E e, Object o) throws Exception { s.addBatch("a" + p); }
  void call2(Connection c, Statement s, String p, int k, E e, Object o) throws Exception { c.prepareCall("a" + p); }
  void ex2(Connection c, Statement s, String p, int k, E e, Object o) throws Exception { s.execute("a" + p, 1); }
  void ql(Connection c, Statement s, String p, int k, E e, Object o) throws Exception { s.executeLargeUpdate("a" + p); }
  void nat(Connection c, Statement s, String p, int k, E e, Object o) throws Exception { c.nativeSQL("a" + p); }
  void ps(PreparedStatement ps, String p) throws Exception { ps.execute("a" + p); }
  void twice(Connection c, Statement s, String p, int k, E e, Object o) throws Exception { s.execute("a" + p);
    s.execute("a" + p); }
  void mix(Connection c, Statement s, String p, int k, E e, Object o) throws Exception { String q = "a" + p;
    s.execute(q);
    s.execute("lit");
    c.prepareStatement(q); }
  static String get() { return "g"; }
  void main2(Connection c, Statement s, String p, int k, E e, Object o) throws Exception { s.execute("a" + p); }
  public static void main(String[] args) throws Exception { Statement s = null; s.execute("a" + args[0]); }
}
