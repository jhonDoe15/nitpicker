package p;
import java.text.*;
import java.time.format.DateTimeFormatter;
import java.util.*;
public class A {
  static final String P = "yyyy-MM-dd hh:mm";
  void a() { new SimpleDateFormat("yyyy-MM-dd hh:mm"); }
  void b() { new SimpleDateFormat("yyyy-MM-dd HH:mm a"); }
  void c() { new SimpleDateFormat("yyyy-MM-dd hh:mm a"); }
  void d() { new SimpleDateFormat("YYYY-MM-dd"); }
  void e() { new SimpleDateFormat("yyyy-MM-dd HH:mm"); }
  void f() { new SimpleDateFormat("yyyy-MM-dd KK:mm"); }
  void g() { new SimpleDateFormat("yyyy-MM-dd kk:mm a"); }
  void h() { new SimpleDateFormat(P); }
  void i() { new SimpleDateFormat("hh:mm", Locale.US); }
  void j() { DateTimeFormatter.ofPattern("yyyy-MM-dd hh:mm"); }
  void k() { SimpleDateFormat s = new SimpleDateFormat(); s.applyPattern("hh:mm"); }
  void l() { new SimpleDateFormat("YYYY-ww"); }
  void m() { new SimpleDateFormat("yyyy-ww"); }
  void n() { new SimpleDateFormat("dd/MM/YYYY HH:mm"); }
  void o() { new SimpleDateFormat("hh 'o''clock' a"); }
  void q() { new SimpleDateFormat("h:mm"); }
  void r() { new SimpleDateFormat("yyyy-MM-dd'T'HH:mm:ss.SSSZ"); }
  void s() { new SimpleDateFormat("MM/dd/yyyy hh:mm:ss"); }
  void t() { new SimpleDateFormat("HH:mm:ss a"); }
  void u() { new SimpleDateFormat("KK:mm a"); }
  void v() { new SimpleDateFormat("kk:mm"); }
  void w() { new SimpleDateFormat("'hh' HH"); }
  void x() { new SimpleDateFormat("YYYY-MM-dd'T'HH"); }
  void y() { new SimpleDateFormat("hh:mm" + "a"); }
}
