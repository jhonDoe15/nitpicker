package p;
import java.sql.*;
public class Order {
  void m123(Statement s, String p) throws Exception {
    s.execute("'" + p + "'");
    s.execute("a, " + p);
    s.execute("b" + p);
  }
  void m132(Statement s, String p) throws Exception {
    s.execute("'" + p + "'");
    s.execute("b" + p);
    s.execute("a, " + p);
  }
  void m213(Statement s, String p) throws Exception {
    s.execute("a, " + p);
    s.execute("'" + p + "'");
    s.execute("b" + p);
  }
  void m231(Statement s, String p) throws Exception {
    s.execute("a, " + p);
    s.execute("b" + p);
    s.execute("'" + p + "'");
  }
  void m312(Statement s, String p) throws Exception {
    s.execute("b" + p);
    s.execute("'" + p + "'");
    s.execute("a, " + p);
  }
  void m321(Statement s, String p) throws Exception {
    s.execute("b" + p);
    s.execute("a, " + p);
    s.execute("'" + p + "'");
  }
  void m32(Statement s, String p) throws Exception {
    s.execute("b" + p);
    s.execute("a, " + p);
  }
  void m23(Statement s, String p) throws Exception {
    s.execute("a, " + p);
    s.execute("b" + p);
  }
  void m21(Statement s, String p) throws Exception {
    s.execute("a, " + p);
    s.execute("'" + p + "'");
  }
  void m12(Statement s, String p) throws Exception {
    s.execute("'" + p + "'");
    s.execute("a, " + p);
  }
  void m31(Statement s, String p) throws Exception {
    s.execute("b" + p);
    s.execute("'" + p + "'");
  }
  void m13(Statement s, String p) throws Exception {
    s.execute("'" + p + "'");
    s.execute("b" + p);
  }
  void m3n(Statement s, String p) throws Exception {
    s.execute("b" + p);
    s.execute("a," + p);
  }
  void mn3(Statement s, String p) throws Exception {
    s.execute("a," + p);
    s.execute("b" + p);
  }
  void m3n1(Statement s, String p) throws Exception {
    s.execute("b" + p);
    s.execute("a," + p);
    s.execute("'" + p + "'");
  }
  void m313(Statement s, String p) throws Exception {
    s.execute("b" + p);
    s.execute("'" + p + "'");
    s.execute("b" + p);
  }
  void m232(Statement s, String p) throws Exception {
    s.execute("a, " + p);
    s.execute("b" + p);
    s.execute("a, " + p);
  }
}
