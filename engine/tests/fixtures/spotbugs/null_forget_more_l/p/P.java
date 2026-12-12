package p;

public class P {
    String f;
    static String s;
    void set() { f = "x"; s = "x"; }
    int in() { return 1; }
    static int sin() { return 1; }
    void vd() { }
    int in2(Object o) { return 1; }
    void b1(P o) {
        o.f = null;
        o.in();
        o.f.length();
    }
    void b2(P o) {
        o.f = null;
        o.vd();
        o.f.length();
    }
    void b3() {
        s = null;
        in();
        s.length();
    }
    void b4() {
        s = null;
        sin();
        s.length();
    }
    void b5(P o) {
        o.f = null;
        in2(o);
        o.f.length();
    }
    void b6(P o) {
        o.f = null;
        int x = o.in2(null);
        o.f.length();
    }
    void b7() {
        f = null;
        this.in();
        f.length();
    }
    void b8() {
        s = null;
        vd();
        s.length();
    }
    void b9(P o) {
        s = null;
        o.in();
        s.length();
    }
    void b10(P o) {
        s = null;
        int y = in2(o);
        s.length();
    }
    void b11() {
        f = null;
        int y = in2(this);
        f.length();
    }
}
