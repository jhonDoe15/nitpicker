package p;

public class V {
    String f;
    int n;
    void log(Object o) {}
    void set(String s) { f = s; }
    int m1(V o) { if (f == null) { log(1); } return f.length(); }
    int m2(V o) { if (f == null) { o.log(1); } return f.length(); }
    int m3(V o) { if (f == null) { n++; } else { log(1); } return f.length(); }
    int m4(V o) { if (f == null) { n++; } else { o.log(1); } return f.length(); }
    int m5(V o) { if (f != null) { n++; } else { log(1); } return f.length(); }
    int m6(V o) { if (f != null) { n++; } else { o.log(1); } return f.length(); }
    int m7(V o) { if (f != null) { log(1); } return f.length(); }
    int m8(V o) { if (f != null) { o.log(1); } return f.length(); }
    int m9(V o) { if (o.f == null) { log(1); } return o.f.length(); }
    int m10(V o) { if (o.f == null) { o.log(1); } return o.f.length(); }
    int m11(V o) { if (o.f == null) { n++; } else { log(1); } return o.f.length(); }
    int m12(V o) { if (o.f == null) { n++; } else { o.log(1); } return o.f.length(); }
    int m13(V o) { if (o.f != null) { n++; } else { log(1); } return o.f.length(); }
    int m14(V o) { if (o.f != null) { n++; } else { o.log(1); } return o.f.length(); }
    int m15(V o) { if (o.f != null) { log(1); } return o.f.length(); }
    int m16(V o) { if (o.f != null) { o.log(1); } return o.f.length(); }
    int m17(V o) { if (f == null) { log(1); return f.length(); } return 0; }
    int m18(V o, boolean b) { if (f == null) { n++; } if (b) { log(1); } return f.length(); }
    int m19(V o) { if (f == null) { n++; } log(1); return f.length(); }
    int m20(V o) { if (f == null) { o.log(1); return f.length(); } return 0; }
    int m21(V o, boolean b) { if (f == null) { n++; } if (b) { o.log(1); } return f.length(); }
    int m22(V o) { if (f == null) { n++; } o.log(1); return f.length(); }
    int m23(V o) { if (o.f == null) { log(1); return o.f.length(); } return 0; }
    int m24(V o, boolean b) { if (o.f == null) { n++; } if (b) { log(1); } return o.f.length(); }
    int m25(V o) { if (o.f == null) { n++; } log(1); return o.f.length(); }
    int m26(V o) { if (o.f == null) { o.log(1); return o.f.length(); } return 0; }
    int m27(V o, boolean b) { if (o.f == null) { n++; } if (b) { o.log(1); } return o.f.length(); }
    int m28(V o) { if (o.f == null) { n++; } o.log(1); return o.f.length(); }
}
