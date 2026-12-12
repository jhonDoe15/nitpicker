package p;

public class H {
    String a;
    String b;
    String c;
    String d;
    Integer e;
    String g;
    String i;
    String j;
    String k;
    String l;
    String n;
    String o;
    H() { Runnable r = () -> { j = "x"; }; r.run(); }
    { g = "init"; }
    void act() {}
    void m_a() {
        if (a == null) {
            act();
            a.length();
        }
    }
    void m_b() {
        if (b == null) {
            act();
            b.length();
        }
    }
    void m_c() {
        if (c == null) {
            act();
            c.length();
        }
    }
    void m_d() {
        if (d == null) {
            act();
            d.length();
        }
    }
    void m_e() {
        if (e == null) {
            act();
            e.intValue();
        }
    }
    void m_g() {
        if (g == null) {
            act();
            g.length();
        }
    }
    void m_i() {
        if (i == null) {
            act();
            i.length();
        }
    }
    void m_j() {
        if (j == null) {
            act();
            j.length();
        }
    }
    void m_k() {
        if (k == null) {
            act();
            k.length();
        }
    }
    void m_l() {
        if (l == null) {
            act();
            l.length();
        }
    }
    void m_n() {
        if (n == null) {
            act();
            n.length();
        }
    }
    void m_o() {
        if (o == null) {
            act();
            o.length();
        }
    }
    void own() { k = "x"; }
    void own2() { Runnable r = new Runnable() { public void run() { l = "x"; } }; }
    static class Z { String n; void w(H h) { h.n = "x"; } }
    void ow3(H h) { h.o = "q"; }
}
