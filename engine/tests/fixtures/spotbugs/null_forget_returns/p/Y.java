package p;

public class Y {
    String f;
    static String sf;
    int n;
    void set(String s) { f = s; }
    static void ssf() { sf = "a"; }
    boolean ok() { return true; }
    int in() { return 1; }
    String wr() { f = "w"; return f; }
    void vd() {}
    int calls() { vd(); return 1; }
    int v1() { if (f == null) { ok(); } return f.length(); }
    int v2() { if (f == null) { in(); } return f.length(); }
    int v3() { if (f == null) { wr(); } return f.length(); }
    int v4() { if (f == null) { calls(); } return f.length(); }
    int v5() { if (f == null) { boolean b = ok(); } return f.length(); }
    int v6() { if (sf == null) { vd(); } return sf.length(); }
    int v7() { if (sf == null) { ok(); } return sf.length(); }
    int v8(Y o) { if (o.f == null) { o.in(); } return o.f.length(); }
    int v9(Y o) { if (sf == null) { o.vd(); } return sf.length(); }
    int v10() { f = null; vd(); return f.length(); }
    int v11() { f = null; ok(); return f.length(); }
    int v12() { sf = null; vd(); return sf.length(); }
    int v13() { sf = null; Math.abs(1); return sf.length(); }
    int v14(Y o) { o.f = null; o.vd(); return o.f.length(); }
    int v15() { if (f == null) { n = in(); } return f.length(); }
    int v16() { if (f == null) { getClass(); } return f.length(); }
    int v17() { if (f == null) { toString(); } return f.length(); }
    int v18() { if (f == null) { log2(); } return f.length(); }
    void log2() { n++; }
}
