package p;
import java.sql.*;
public class Quotes {
  String f; static String SF = "x"; static final String C = "'";
  void a1(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute(new StringBuilder("a").append(k).toString()); }
  void a2(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception { StringBuilder b = new StringBuilder("a"); b.append(k); s.execute(b.toString()); }
  void a3(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception { StringBuilder b = new StringBuilder("a"); b.append(1); s.execute(b.toString()); }
  void a4(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("a" + k); }
  void a5(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("a" + SF); }
  void a6(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("a" + p); }
  void a7(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("a" + 'x'); }
  void a8(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("a" + (char) k); }
  void a9(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("a" + z); }
  void b1(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("a" + 1.5 * k); }
  void b2(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("a" + Integer.valueOf(k)); }
  void b3(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute(new StringBuilder().append(k).toString()); }
  void b4(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute(String.valueOf(k)); }
  void b5(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("a" + String.valueOf(k)); }
  void b6(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception { int n = k; String q = "a" + n; s.execute(q); }
  void b7(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("a" + o); }
  void b8(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("a" + k + p); }
  void b9(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("a" + f); }
  void c1(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("a" + get()); }
  void c2(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception { String a = "x"; String q = "b" + a; s.execute(q); }
  void c3(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("a" + (z ? "b" : "c")); }
  void c4(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception { String q = "a"; if (z) q += " b"; s.execute(q); }
  void d1(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("a'" + p + "'"); }
  void d2(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("'" + p + "'x"); }
  void d3(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("'" + "'" + p); }
  void d4(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("('" + p + "')"); }
  void d5(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("a" + "'" + p + "'" + "b"); }
  void d6(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute(p + "' x '"); }
  void d7(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute(p + "'" + p); }
  void d8(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("'" + p + "=" + p + "'"); }
  void d9(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("'" + k + "'"); }
  void e1(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("' " + p); }
  void e2(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("a.'" + p + "'.b"); }
  void e3(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("_'" + p + "'_"); }
  void e4(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("'" + SF + "'" + p); }
  void e5(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("'" + "x" + "'" + p); }
  void f1(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("a,b " + p); }
  void f2(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("a ,  " + p); }
  void f3(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute(p + " , b"); }
  void f4(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute(",a" + p); }
  void f5(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("a,\n" + p); }
  void f6(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute(p + "a,"); }
  void f7(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("," + k); }
  void f8(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("a, " + "b" + p); }
  void f9(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("a" + p + ",b" + p); }
  void g1(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("a'" + p); }
  void g2(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("'" + p + "' and x='" + p + "'"); }
  void g3(Statement s, String p, int k, boolean z, Object o, Connection c) throws Exception {  s.execute("'" + SF + "'" + p); }
  static String get() { return "g"; }
}
