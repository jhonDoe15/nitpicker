package p;
import java.text.*;
public class A {
  void a(int x, String y) { new SimpleDateFormat("hh:mm"); }
  void b() { new SimpleDateFormat("YYYYMM"); }
  void c() { new SimpleDateFormat("YYYYdd"); }
  void d() { new SimpleDateFormat("YYYY-ww-dd"); }
  void e() { new SimpleDateFormat("YYYY HH"); }
  void f() { new SimpleDateFormat("YYYY-DDD"); }
  void g() { new SimpleDateFormat("YY-MM"); }
  void h() { new SimpleDateFormat("Y-M-d"); }
  void i() { new SimpleDateFormat("YYYY-MM-dd hh:mm a"); }
  A() { new SimpleDateFormat("hh"); }
  class In { void m() { new SimpleDateFormat("hh"); } }
  void j() { Runnable r = () -> new SimpleDateFormat("hh"); }
  void k() { final String p = "hh"; new SimpleDateFormat(p + ":mm"); }
  void l(boolean b) { String p = b ? "hh" : "HH"; new SimpleDateFormat(p); }
  void m() { String p = "hh"; p = "HH"; new SimpleDateFormat(p); }
  void n() { new SimpleDateFormat("yyyy-MM-dd").applyPattern("hh"); }
}
