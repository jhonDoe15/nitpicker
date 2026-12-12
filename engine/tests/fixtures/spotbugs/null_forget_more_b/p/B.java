package p;

import java.util.function.*;

public class B {
    String f;
    String g;
    static String s;
    void set() { f = "x"; g = "y"; s = "z"; }
    void n1() {
        f = null;
        Runnable r = () -> System.out.println(g);
        f.length();
    }
    void n2() {
        f = null;
        Runnable r = () -> set();
        f.length();
    }
    void n3() {
        f = null;
        B o = new B();
        Runnable r = o::set;
        f.length();
    }
    void n4() {
        f = null;
        Runnable r = new Runnable() { public void run() { } };
        f.length();
    }
    void n5() {
        f = null;
        Object o = new Object() { int k = g.length(); };
        f.length();
    }
    void n6() {
        f = null;
        Supplier<String> r = super::toString;
        f.length();
    }
    void n7() {
        f = null;
        Object o = new Thread(this::set);
        f.length();
    }
    void n8() {
        f = null;
        Function<String,Integer> r = String::length;
        f.length();
    }
    void n9() {
        f = null;
        Object o = this;
        f.length();
    }
    void n10() {
        f = null;
        Object o = new C(this);
        f.length();
    }
    void n11() {
        f = null;
        Object o = new C(null);
        f.length();
    }
    void n12() {
        f = null;
        Object o = new C(g);
        f.length();
    }
}
class C { C(Object o) {} }
