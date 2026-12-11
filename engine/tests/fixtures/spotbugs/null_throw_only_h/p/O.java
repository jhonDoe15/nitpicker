package p;

public class O {
    static int d(String s) { return s.length(); }
    void log(Object o) {}
    int h1(String s, boolean b) {
        if (s == null) { log(1); }
        if (b) { log(d(s)); throw new IllegalStateException(); }
        return 1;
    }
    int h2(String s, boolean b) {
        if (s == null) { log(1); }
        if (b) { return s.length(); }
        throw new IllegalStateException();
    }
    int h3(String s, boolean b) {
        if (s == null) { log(1); }
        int n = s.length();
        if (b) { throw new IllegalStateException(); }
        return n;
    }
    int h4(String s, boolean b) {
        if (s == null) { log(1); }
        int n = s.length();
        throw new IllegalStateException();
    }
    int h5(String s, boolean b) {
        if (s == null) { log(1); }
        int n = s.length();
        for (;;) { log(n); }
    }
    int h7(String s, boolean b) {
        if (s == null) { log(1); }
        int n = s.length();
        if (b) { return n; } else { throw new IllegalStateException(); }
    }
}
