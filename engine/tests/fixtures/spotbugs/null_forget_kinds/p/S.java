package p;

import java.util.*;

public abstract class S extends Base {
    String f;
    static String sf;
    int n;
    void log(Object o) {}
    void set(String s) { f = s; }
    static void ssf() { sf = "a"; }
    static void st2(Object o) {}
    abstract void abs();
    @Override public String toString() { return "S"; }
    int s1() { if (f == null) { synchronized (this) { n++; } } return f.length(); }
    int s2() { if (f == null) { st2(this); } return f.length(); }
    int s4(S o) { if (o.f == null) { st2(o); } return o.f.length(); }
    int s5() { if (sf == null) { Other2.noopS(); } return sf.length(); }
    int s6(Other2 x) { if (sf == null) { x.noop(); } return sf.length(); }
    int s7() { if (f == null) { new Other2(); } return f.length(); }
    int s8() { if (f == null) { abs(); } return f.length(); }
    int s10() { if (f == null) { baseCall(); } return f.length(); }
    int s12() { if (f == null) { toString(); } return f.length(); }
    int s13() { if (f == null) { Other2.take(this); } return f.length(); }
    int s15(Object lock) { if (f == null) { synchronized (lock) { n++; } } return f.length(); }
    int s16() { if (f == null) { baseField = 1; } return f.length(); }
    int s17() { if (f == null) { n = Objects.hash(1); } return f.length(); }
    class In {
        int i1() { if (f == null) { log(1); } return f.length(); }
        int i2() { if (f == null) { n++; } return f.length(); }
    }
}
class Base { int baseField; void baseCall() {} }
class Other2 { static void noopS() {} void noop() {} static void take(Object o) {} }
class L2 extends ArrayList<String> {
    String f;
    void set(String s) { f = s; }
    int l1() { if (f == null) { size(); } return f.length(); }
    int l2() { if (f == null) { clear(); } return f.length(); }
}
