package p;
public class St {
    static String x;
    static String y;
    static String z;
    static String v;
    static { z = "a"; }
    static void wv() { v = "a"; }
    static void use(String s) { s.length(); }
    void inst(String s) { s.length(); }
    void t1() { x = null; use(x); }
    void t2() { x = null; inst(x); }
    void t3() { if (y == null) use(y); }
    void t4() { if (z == null) use(z); }
    void t5() { if (v == null) use(v); }
    void t6() { if (v == null) inst(v); }
}
