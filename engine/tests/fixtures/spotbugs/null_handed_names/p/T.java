package p;
public class T {
    static void use(String s) { s.length(); }
    void use2(String s) { s.length(); }
    int a1(boolean b) { String s = b ? null : "x"; return s.length(); }
    int a2(boolean b) { String s = b ? "x" : null; return s.length(); }
    void a3(boolean b) { String s = b ? null : "x"; use(s); }
    void a4(boolean b) { String s = b ? "x" : null; use(s); }
    void a5(boolean b) { String s = null; if (b) s = "x"; use(s); }
    void a6(boolean b) { String s; if (b) s = "x"; else s = null; use(s); }
    void a7(boolean b) { String s; if (b) s = null; else s = "x"; use(s); }
    void a8(boolean b) { use(b ? null : "x"); }
    void a9(boolean b, String t) { String s = b ? null : t; use(s); }
    void a10(boolean b) { String s = b ? null : "x"; use2(s); }
    void a11(boolean b) { String s = null; if (b) { s = "x"; } else { System.out.println(); } use(s); }
    int b7(boolean b) { String s; if (b) s = null; else s = "x"; return s.length(); }
    int b6(boolean b) { String s; if (b) s = "x"; else s = null; return s.length(); }
    int b8(boolean b) { String s = "x"; while (b) s = null; return s.length(); }
    void b9(boolean b) { String s = "x"; while (b) s = null; use(s); }
}
