package p;
import java.util.Objects;
public class Q {
    String fld;
    static void use(String s) { s.length(); }
    void a(boolean b) { String s = b ? null : "x"; Chk.checkX(fld); use(s); }
    void b(boolean b) { Chk.checkX(fld); String s = b ? null : "x"; use(s); }
    void c(boolean b) { String s = b ? null : "x"; Chk.checked(fld); use(s); }
    void d(boolean b) { String s = b ? null : "x"; Chk.Check(fld); use(s); }
    void e(boolean b) { String s = b ? null : "x"; Chk.assertion(fld); use(s); }
    void f(boolean b) { String s = b ? null : "x"; Chk.verifyNotNull(fld); use(s); }
    void g(boolean b) { String s = b ? null : "x"; Chk.doCheck(fld); use(s); }
    void h(boolean b) { String s = b ? null : "x"; Chk.requireNonNull(fld); use(s); }
    void i(boolean b) { Objects.requireNonNull(fld); String s = b ? null : "x"; s.length(); }
    void j(boolean b) { String s = b ? null : "x"; if (b) { Chk.checkX(fld); } use(s); }
    void k(boolean b) { String s = b ? null : "x"; s.length(); java.util.function.Supplier<String> r = new Object()::toString; }
}
