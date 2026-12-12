package p;

import java.util.*;

public class F {
    void log(Object o) {}
    int z1(String s) {
        if (s == null) { log(1); }
        if (s == null) { throw new NullPointerException(); }
        return s.length();
    }
    int z2(String s) {
        if (s == null) { log(1); }
        if (s == null) { throw new NullPointerException("x"); }
        log(2);
        return 1;
    }
    int z3(String s, boolean b) {
        if (s == null) { log(1); }
        if (b && s == null) { throw new NullPointerException("x"); }
        return 1;
    }
    int z4(String s) {
        if (s == null) { log(1); }
        Objects.requireNonNull(s);
        return s.length();
    }
    int z5(String s) {
        if (s == null) { log(1); }
        if (s == null) { throw new IllegalArgumentException("x"); }
        return s.length();
    }
    int z6(String s) {
        if (s == null) { log(1); }
        if (s == null) { log(3); throw new NullPointerException("x"); }
        return s.length();
    }
    int z7(String s) {
        if (s == null) { log(1); }
        if (s != null) { return s.length(); }
        throw new NullPointerException("x");
    }
    int z8(String s, boolean b) {
        if (b) { s = null; }
        if (s == null) { throw new NullPointerException("x"); }
        return s.length();
    }
    int z9(String s, boolean b) {
        String t = b ? null : "a";
        if (t == null) { throw new NullPointerException("x"); }
        return t.length();
    }
    int z10(String s, boolean b) {
        String t = b ? null : "a";
        if (t == null) { throw new IllegalStateException("x"); }
        return 1;
    }
    int z11(int k) {
        String s = null;
        switch (k) {
            case 1: s = "a"; break;
            default: throw new IllegalStateException();
        }
        return s.length();
    }
    int z12(int k) {
        String s = null;
        switch (k) {
            case 1: s = "a"; break;
            case 2: s = "b"; break;
            default: log(1);
        }
        return s.length();
    }
    int z13(int k) {
        String s = null;
        switch (k) {
            case 1: s = "a"; break;
            default: s = null;
        }
        return s.length();
    }
    int z14(String t) {
        String s = null;
        switch (t) {
            case "a": s = "a"; break;
            case "b": s = "b"; break;
            default: break;
        }
        return s.length();
    }
    int z15(String t) {
        String s = null;
        switch (t) {
            case "a": s = "a"; break;
            case "b": s = "b"; break;
        }
        return s.length();
    }
    int z16(E e) {
        String s = null;
        switch (e) {
            case A: s = "a"; break;
            case B: s = "b"; break;
        }
        return s.length();
    }
    int z18(E e) {
        String s = null;
        switch (e) {
            case A -> s = "a";
            case B -> s = "b";
            default -> { }
        }
        return s.length();
    }
    int z19(int k) {
        String s = null;
        switch (k) {
            case 1: s = "a";
            case 2: s = "b"; break;
            default: log(1); break;
        }
        return s.length();
    }
    int z20(int k) {
        String s = null;
        switch (k) {
            default: log(1); break;
            case 1: s = "a"; break;
        }
        return s.length();
    }
    enum E { A, B }
}
