package p;
import java.sql.*;
public class Values {
  String f; static String SF = "x"; static final String C = "'";
  void q1(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("'" + p + "'"); }
  void q2(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("x = '" + p + "' and y"); }
  void q3(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("'%" + p + "%'"); }
  void q4(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("\"" + p + "\""); }
  void q5(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("' " + p + " '"); }
  void q6(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("a'b" + p + "c'd"); }
  void q7(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("'" + p + "x" + "'"); }
  void q8(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("'" + p + p + "'"); }
  void q9(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute(C + p + C); }
  void qa(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("'" + p + "', " + p); }
  void qb(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("''" + p + "'"); }
  void qc(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception { StringBuilder b = new StringBuilder("'"); b.append(p); b.append("'"); s.execute(b.toString()); }
  void qd(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception { StringBuilder b = new StringBuilder(); b.append('\''); b.append(p); b.append('\''); s.execute(b.toString()); }
  void qe(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception { String q = "'" + p; q = q + "'"; s.execute(q); }
  void qf(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception { String q = "'" + p; s.execute(q + "'"); }
  void qg(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception { String q = "a" + p; s.execute("'" + q + "'"); }
  void qh(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("= '" + k + "'" + p); }
  void co1(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("a" + "," + p); }
  void co2(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute(p + ","); }
  void co3(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception { StringBuilder b = new StringBuilder(); b.append(p); b.append(','); s.execute(b.toString()); }
  void co4(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("a,b " + k); }
  void co5(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception { String q = "a,"; q = q + p; s.execute(q); }
  void v1(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception { String q = "a"; s.execute(q); }
  void v2(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception { String q = "a"; String r2 = q; s.execute(q); }
  void v3(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception { String q; if (z) q = "a"; else q = p; s.execute(q); }
  void v4(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception { String q = p; if (z) q = "a"; s.execute(q); }
  void v5(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception { String q = f; s.execute(q); }
  void v6(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception { String q = get(); s.execute(q); }
  void v7(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception { p = "a" + p; s.execute(p); }
  void v8(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception { p = get(); s.execute(p); }
  void v9(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute((String) o); }
  void va(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute(p.toString()); }
  void vb(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute(p.trim()); }
  void vc(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception { String q = p.toString(); s.execute(q); }
  void vd(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("a" + SF); }
  void ve(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute(SF + p); }
  void vf(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute(z ? p : p); }
  void vg(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute(z ? p : "a"); }
  void vh(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception { String q = z ? p : "a"; s.execute(q); }
  void vi(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute(String.valueOf(p)); }
  void vj(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute(new String(p)); }
  void vk(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute(o + ""); }
  void vl(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("" + p); }
  void vm(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute(p + ""); }
  void w1(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception { this.f = "a" + p; String q = this.f; s.execute(q); }
  void w2(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception { StringBuilder b = new StringBuilder(); if (z) b.append(p); s.execute(b.toString()); }
  void w3(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception { StringBuilder b = new StringBuilder("a"); b.append(k); s.execute(b.toString()); }
  void w4(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception { StringBuilder b = new StringBuilder("a").append(1).append('c').append("d"); s.execute(b.toString()); }
  void w5(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception { StringBuilder b = new StringBuilder(); b.append(get()); s.execute(b.toString()); }
  void w6(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute(new StringBuffer("a").append(p).toString()); }
  void w7(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception { StringBuilder b = new StringBuilder(p); s.execute(b.toString()); }
  void w8(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute(new StringBuilder("a").append(SF).toString()); }
  void w9(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception { StringBuilder b = new StringBuilder("a"); b.append(p); s.execute(b.substring(1)); }
  void x1(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception { String q = "a"; try { q = q + p; } catch (Exception y) { } s.execute(q); }
  void x2(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception { String q = "a"; switch (k) { case 1: q = "b"; break; case 2: q = "c"; break; default: } s.execute(q); }
  void x3(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception { String q; try { q = get(); } catch (Exception y) { q = "a"; } s.execute(q); }
  void x4(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception { String x = p == null ? "" : p; s.execute(x); }
  void me(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception { try { s.execute("a"); } catch (SQLException ex) { s.execute(ex.getMessage()); } }
  static String get() { return "g"; }
}
