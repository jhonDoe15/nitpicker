package p;

public class Q {
    String f;
    String g;
    int n;
    Runnable r;
    void log(Object o) {}
    void set(String s) { f = s; }
    void setG(String s) { g = s; }
    void viaSet() { set("x"); }
    void nul() { f = null; }
    static void sm() {}
    void hand(Object o) {}
    final void fin() {}
    void over() {}
    int p1() { if (f == null) { set("a"); } return f.length(); }
    int p2() { if (f != null) { log(1); } set("b"); return f.length(); }
    int p3() { if (f != null) { log(1); } r.run(); return f.length(); }
    int p4() { if (f != null) { log(1); } synchronized (this) { n++; } return f.length(); }
    int p5() { if (f != null) { log(1); } new Q().hand(this); return f.length(); }
    int p6() { if (f != null) { log(1); } over(); return f.length(); }
    int p7() { if (f != null) { log(1); } viaSet(); return f.length(); }
    int p8() { if (f != null) { log(1); } setG("x"); return f.length(); }
    int p9() { if (f != null) { log(1); } sm(); return f.length(); }
    int p10() { if (f != null) { log(1); } fin(); return f.length(); }
    int p11() { if (f != null) { log(1); } nul(); return f.length(); }
    int p12() { if (f != null) { log(1); } this.log(2); return f.length(); }
    int p13() { if (f != null) { n++; } else { set("c"); } return f.length(); }
    int p14() { if (f != null) { log(1); } hand(this); return f.length(); }
    int p15() { if (f != null) { log(1); } String s = toString(); return f.length() + s.length(); }
    int p16() { if (f != null) { log(1); } g = null; return f.length(); }
    int p17(Q o) { if (f != null) { log(1); } o.set("z"); return f.length(); }
    int p18() { if (f == null) { log(1); } log(2); return f.length(); }
    int p19() { if (f == null) { nul(); } return f.length(); }
    int p20() { if (f != null) { log(1); } else { log(2); } return f.length(); }
}
class Q2 extends Q {
    @Override void over() { f = null; }
    int s1() { if (f != null) { log(1); } super.over(); return f.length(); }
    int s2() { if (f != null) { log(1); } over(); return f.length(); }
}
