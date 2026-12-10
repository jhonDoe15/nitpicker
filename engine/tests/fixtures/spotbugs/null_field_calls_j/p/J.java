package p;

public class J {
    String f;
    String g;
    final String h = null;
    void log(Object o) {}
    void set(String s) { f = s; }
    int b1() { if (f != null) { log(1); } return f.length(); }
    int b2() { if (this.f != null) { log(1); } return this.f.length(); }
    int b3() { if (g != null) { log(1); } return g.length(); }
    int b4() { if (f != null) { log(1); } return f.length() + 1; }
    int b5() { if (f != null) { log(1); } int n = f.length(); return n; }
    int b6() { if (f != null) { log(1); } return f.hashCode(); }
    int b7() { if (f != null) { log(1); } return f.trim().length(); }
    int b8() { if (f != null) { log(1); } log(f.length()); return 1; }
    int b9() { if (f != null) { log(1); } return f.charAt(0); }
    int b10() { if (f != null) { log(1); } return f.length(); }
    int b11() { if (f == null) { log(1); } return f.length(); }
    int b12(J o) { if (o.f != null) { log(1); } return o.f.length(); }
    int b13() { if (f != null && g != null) { log(1); } return f.length(); }
}
