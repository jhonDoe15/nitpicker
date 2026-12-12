package p;
import java.util.Objects;
import java.util.function.Supplier;
public class M {
    String fld;
    M other;
    static void use(String s) { s.length(); }
    void use2(String s) { s.length(); }
    class In { In(String s) {} }
    void a(boolean b) { String s = b ? null : "x"; use(s); Objects.requireNonNull(fld); }
    void c(boolean b) { String s = b ? null : "x"; s.length(); Objects.requireNonNull(fld, "m"); }
    void d(boolean b) { String s = b ? null : "x"; Objects.requireNonNull(fld); use2(s); }
    void e(boolean b) { String s = b ? null : "x"; s.length(); if (b) { Objects.requireNonNull(fld); } }
    void f(boolean b) { String s = b ? null : "x"; s.length(); Runnable r = () -> Objects.requireNonNull(fld); }
    void g(boolean b) { String s = b ? null : "x"; s.length(); other.new In("a"); }
    void h(boolean b) { String s = b ? null : "x"; s.length(); this.new In("a"); }
    void i(boolean b) { String s = b ? null : "x"; s.length(); Supplier<Integer> r = fld::length; }
    void j(boolean b) { String s = b ? null : "x"; s.length(); Supplier<String> r = this::toString; }
    void k() { use(null); Objects.requireNonNull(fld); }
    void l() { String s = null; s.length(); Objects.requireNonNull(fld); }
    void m(boolean b) { String s = b ? null : "x"; s.length(); Objects.requireNonNullElse(fld, "a"); }
    void n(boolean b) { String s = b ? null : "x"; s.length(); new Object() { void z() { Objects.requireNonNull(fld); } }; }
}
