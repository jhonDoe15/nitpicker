package p;

public class T {
    static String sf;
    int n;
    StringBuilder sb = new StringBuilder();
    void log(Object o) {}
    static void ssf() { sf = "a"; }
    static void st() {}
    int t1() { if (sf == null) { Math.abs(n); } return sf.length(); }
    int t2() { if (sf == null) { Integer.parseInt("1"); } return sf.length(); }
    int t3() { if (sf == null) { sb.append(1); } return sf.length(); }
    int t4() { if (sf == null) { new T3(); } return sf.length(); }
    int t5() { if (T3.of == null) { log(1); } return T3.of.length(); }
    int t6() { if (T3.of == null) { st(); } return T3.of.length(); }
    int t7() { if (T3.of == null) { T3.noop(); } return T3.of.length(); }
    int t8(T3 x) { if (T3.of == null) { x.inst(); } return T3.of.length(); }
    int t9(T3 x) { if (sf == null) { x.inst(); } return sf.length(); }
    int t10() { if (sf == null) { T4.noop(); } return sf.length(); }
    int t11() { if (sf == null) { synchronized (this) { n++; } } return sf.length(); }
    int t12() { if (sf == null) { toString(); } return sf.length(); }
    int t13() { if (sf == null) { String.valueOf(1); } return sf.length(); }
    int t14() { if (sf == null) { Thread.yield(); } return sf.length(); }
}
class T3 { static String of; static void w() { of = "x"; } static void noop() {} void inst() {} }
class T4 { static void noop() {} }
