package p;

public class N {
    String f;
    void set() { f = "x"; }
    boolean ok() { return true; }
    void vd() { }
    int in() { return 1; }
    Object ob() { return null; }
    boolean ok2(int a) { return a > 0; }
    void a1() {
        f = null;
        ok();
        f.length();
    }
    void a2() {
        f = null;
        vd();
        f.length();
    }
    void a3() {
        f = null;
        in();
        f.length();
    }
    void a4() {
        f = null;
        ob();
        f.length();
    }
    void a5() {
        f = null;
        ok2(1);
        f.length();
    }
    void a6() {
        f = null;
        boolean b = ok();
        f.length();
    }
}
