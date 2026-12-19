package p;
import java.text.*;
import java.time.format.DateTimeFormatter;
import java.util.*;
public class A {
  void a() { new SimpleDateFormat("yyyy-MM-DD"); }
  void b() { new SimpleDateFormat("DD"); }
  void c() { DateTimeFormatter.ofPattern("hh:mm", Locale.US); }
  void d() { new SimpleDateFormat("hh:mm", DateFormatSymbols.getInstance()); }
  void e() { SimpleDateFormat s = new SimpleDateFormat(); s.applyLocalizedPattern("hh:mm"); }
  void f(String x) { new SimpleDateFormat(x); }
  void g() { String p = "hh:mm"; new SimpleDateFormat(p); }
  void h() { new SimpleDateFormat("yyyy-MM-dd HH:mm:ss.SSS"); }
  void i() { new SimpleDateFormat("YYYY"); }
  void j() { new SimpleDateFormat("yyyy-MM-dd'T'hh:mm:ss"); }
  void k() { new SimpleDateFormat("hh:mm aa"); }
  void l() { new SimpleDateFormat("HH:mm:ss'a'"); }
  void m() { DateTimeFormatter.ofPattern("uuuu-MM-dd HH:mm a"); }
  void n() { new SimpleDateFormat("YYYY-MM-dd HH:mm a"); }
  void o() {
    new SimpleDateFormat(
        "hh:mm");
  }
  void q() { new SimpleDateFormat("hh:mm"); new SimpleDateFormat("YYYY"); }
  void r() { new SimpleDateFormat("EEE, MMM d, ''yy"); }
  void s() { DateTimeFormatter.ofPattern("YYYY-MM-dd"); }
  void t() { new SimpleDateFormat("yyyyMMddhhmmss"); }
  void u() { new SimpleDateFormat("hh'h'mm a"); }
  static final SimpleDateFormat F = new SimpleDateFormat("hh:mm");
  void v() { new java.text.SimpleDateFormat("YYYY-MM-dd", Locale.ROOT); }
  void w() { new SimpleDateFormat("hh:mm"); new SimpleDateFormat("hh:mm"); }
}
