package p;
import java.text.*;
import java.time.format.*;
import java.util.*;
public class A {
    static final String P1 = "yyyy-MM-dd hh:mm";
    static final String DATE = "yyyy-MM-dd";
    static final String P2 = DATE + " HH:mm a";
    private final String inst = "YYYY-MM-dd";
    static final DateTimeFormatter F = DateTimeFormatter.ofPattern("dd/MM/YYYY");
    static final SimpleDateFormat S = new SimpleDateFormat(P1);
    void a() { new SimpleDateFormat(P2); }
    void b() { new SimpleDateFormat(DATE + " hh:mm"); }
    void c() { new SimpleDateFormat(inst); }
    void d() { String p = "hh:mm"; new SimpleDateFormat(p, Locale.US); }
    void e(boolean x) { String p = x ? "hh:mm" : "HH:mm"; new SimpleDateFormat(p); }
    void f() { DateTimeFormatter.ofPattern("hh:mm", Locale.US); }
    void g() { new SimpleDateFormat("'T'hh:mm"); new SimpleDateFormat("hh 'a'"); }
    void h() { new SimpleDateFormat("yyyy-MM-dd'T'HH:mm:ss.SSSXXX"); new SimpleDateFormat("h:mm a"); new SimpleDateFormat("KK:mm"); }
    void i() { SimpleDateFormat s = new SimpleDateFormat(); s.applyPattern("kk:mm a"); }
    void j() { new DateTimeFormatterBuilder().appendPattern("hh:mm").toFormatter(); }
    void k() { Runnable r = () -> new SimpleDateFormat("hh:mm"); }
    A() { new SimpleDateFormat("hh:mm"); }
    static { new SimpleDateFormat("HH a"); }
    void l() { new SimpleDateFormat("hh:mm"); new SimpleDateFormat("HH:mm a"); }
    void m() { final String x = "hh"; new SimpleDateFormat(x + ":mm"); }
    void n() { new SimpleDateFormat("YYYY"); new SimpleDateFormat("YYYY-ww"); new SimpleDateFormat("YYYY-MM-ww"); }
    void o() { new SimpleDateFormat("hh:mm''a"); new SimpleDateFormat("''hh:mm"); }
    void q() { String.format("x"); new SimpleDateFormat(String.valueOf("hh")); }
    void r() { new SimpleDateFormat("hh:mm".trim()); }
    static String pat() { return "hh:mm"; }
    void s() { new SimpleDateFormat(pat()); }
    void t() { String p; p = "hh:mm"; new SimpleDateFormat(p); }
    void u() { new SimpleDateFormat(P1 + ""); new SimpleDateFormat("" + 1 + "hh"); }
    void v() { DateTimeFormatter.ofPattern("uuuu-MM-dd hh:mm"); DateTimeFormatter.ofPattern("YYYY-MM-dd"); }
}
