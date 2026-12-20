package p;
import java.text.*;
import java.time.format.*;
import java.util.*;
public class A implements K {
    void a() { DateTimeFormatter.ofPattern(K.DT); }
    void b() { DateTimeFormatter.ofPattern(C.P, Locale.ROOT); }
    void c() { new SimpleDateFormat(TIME); }
    void d() { new SimpleDateFormat(C.nonFinal); }
    void e() { DateTimeFormatter.ofPattern(C.P + " HH:mm"); }
    void f() { new SimpleDateFormat(K.TIME + " a"); new SimpleDateFormat(TIME, Locale.US); }
    void g() { String p = C.P; new SimpleDateFormat(p); }
    void h() { DateTimeFormatter f = new DateTimeFormatterBuilder().appendPattern("hh").toFormatter(); }
    void i() { new SimpleDateFormat(cond() ? "hh" : "HH"); }
    boolean cond() { return true; }
}
