package p;

public class N {
    static int d(String s) { return s.length(); }
    void log(Object o) {}
    void g1(String s) {
        if (s == null) { log(1); }
        throw new IllegalStateException("x" + d(s));
    }
    void g2(String s) {
        if (s == null) { log(1); }
        throw new IllegalStateException(String.valueOf(d(s)));
    }
    void g3(String s) {
        if (s == null) { log(1); }
        d(s);
        throw new IllegalStateException();
    }
    void g4(String s, boolean b) {
        if (s == null) { log(1); }
        if (b) { throw new IllegalStateException(String.valueOf(d(s))); }
        log(2);
    }
    int g5(String s) {
        if (s == null) { log(1); }
        throw new IllegalStateException(s.trim());
    }
    int g6(String s) {
        if (s == null) { log(1); }
        throw new IllegalStateException(String.valueOf(s.length()));
    }
    int g7(String s) {
        if (s == null) { log(1); }
        throw new IllegalStateException(String.valueOf(new Object[]{ d(s) }));
    }
}
