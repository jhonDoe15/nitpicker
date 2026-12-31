package crowd;

class OneLetter {
    String o, f, uu;
    int c() { return o.length() + f.length() + uu.length(); }
}
class TwoLeft {
    String o, f;
    int d = 1;
    int c() { return o.length() + f.length() + d; }
}
class WithStatic {
    String o, f;
    static int d;
    int c() { return o.length() + f.length() + d; }
}
class WithNull {
    String x;
    boolean c;
    String nn = null;
    int m() { return c ? 1 : x.length() + nn.length(); }
}
class SixReaders {
    String ab5;
    void a1() { ab5.length(); }
    void a2() { ab5.length(); }
    void a3() { ab5.length(); }
    void a4() { ab5.length(); }
    void a5() { ab5.length(); ab5.length(); }
    void a6() { ab5.length(); }
    void a7() { String s = ab5; }
}
class SevenReaders {
    String ab6;
    void a1() { ab6.length(); }
    void a2() { ab6.length(); }
    void a3() { ab6.length(); }
    void a4() { ab6.length(); }
    void a5() { ab6.length(); }
    void a6() { ab6.length(); }
    void a7() { ab6.length(); }
}
class SevenNull {
    String ab7 = null;
    void a1() { ab7.length(); }
    void a2() { ab7.length(); }
    void a3() { ab7.length(); }
    void a4() { ab7.length(); }
    void a5() { ab7.length(); }
    void a6() { ab7.length(); }
    void a7() { ab7.length(); }
}
class SevenNullSaved implements java.io.Serializable {
    String ab8 = null;
    void a1() { ab8.length(); }
    void a2() { ab8.length(); }
    void a3() { ab8.length(); }
    void a4() { ab8.length(); }
    void a5() { ab8.length(); }
    void a6() { ab8.length(); }
    void a7() { ab8.length(); }
}
