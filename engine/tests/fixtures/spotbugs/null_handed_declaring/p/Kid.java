package p;
public class Kid extends D {
    void a() { new Kid().inst(null); Kid s = new Kid(); s.inst(null); }
    void b() { Kid.stat(null); }
    void c(boolean b) { String z = b ? null : "a"; inst(z); }
    void d() { pack(null); new Kid().pack(null); }
    void e() { new Object() { void m() { inst(null); } }.m(); }
    class In { void x() { inst(null); } }
    void f(boolean b) { String t = b ? null : "x"; this.inst(t); }
}
