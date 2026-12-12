package p;

public class Sub extends H {
    void w() { super.a = "x"; }
    void w2() { this.b = "y"; }
    void w3() { c += "z"; }
    void w4(H h) { h.d = "q"; }
    void w5() { e++; }
    void w7() { Runnable r = () -> { i = "x"; }; }
}
