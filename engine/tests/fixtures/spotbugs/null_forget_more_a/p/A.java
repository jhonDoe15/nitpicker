package p;

import java.util.*;
import java.util.function.*;

public class A extends Base {
    String f;
    String g;
    static String s;
    A other;
    void set() { f = "x"; g = "y"; s = "z"; }
    static void sset() { s = "q"; }
    void m1() {
        f = null;
        sup();
        f.length();
    }
    void m2() {
        f = null;
        inherited();
        f.length();
    }
    void m3() {
        f = null;
        iface();
        f.length();
    }
    void m4() {
        f = null;
        Runnable r = () -> {};
        r.run();
        f.length();
    }
    void m5() {
        f = null;
        Runnable r = this::set;
        r.run();
        f.length();
    }
    void m6() {
        f = null;
        List<String> l = new ArrayList<>();
        l.add("a");
        f.length();
    }
    void m7() {
        f = null;
        String.valueOf(1);
        f.length();
    }
    void m8() {
        f = null;
        va(1, 2, 3);
        f.length();
    }
    void m9() {
        f = null;
        new A().set();
        f.length();
    }
    void m10() {
        f = null;
        Objects.requireNonNull(g);
        f.length();
    }
    void m11() {
        f = null;
        System.out.println("x");
        f.length();
    }
    void m12() {
        f = null;
        this.other.hello();
        f.length();
    }
    void m13() {
        f = null;
        super.toString();
        f.length();
    }
    void m14() {
        f = null;
        sset2();
        f.length();
    }
    static void sset2() { }
    void va(int... x) {}
    void sup() {}
    void hello() {}
    void iface() { I.super_(); }
    interface I { static void super_() {} }
}
class Base {
    void inherited() {}
}
