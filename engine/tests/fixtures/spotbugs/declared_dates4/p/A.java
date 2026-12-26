package p;
import java.time.format.*;
public class A {
  void a() { new DateTimeFormatterBuilder().appendPattern("hh:mm"); }
  void b() { new java.text.SimpleDateFormat("yyyy").applyPattern("YYYY-MM"); }
  static final String X = "hh";
  String fld = "hh";
  void c() { new java.text.SimpleDateFormat(X); }
  void d() { new java.text.SimpleDateFormat(fld); }
  void e() { new java.text.SimpleDateFormat(String.valueOf("hh")); }
  void f() { new java.text.SimpleDateFormat("hh".toString()); }
  void g() { new java.text.SimpleDateFormat(("hh")); }
}
