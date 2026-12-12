package p;
import java.util.*;
public class C {
    static void c1(boolean b) {
        String s = b ? null : "x";
        if (s == null) throw new NullPointerException("s");
        s.length();
    }
    static void c2(boolean b) {
        String s = b ? null : "x";
        try {
            if (s == null) { throw new NullPointerException(); }
        } catch (NullPointerException e) { }
    }
    static void c3(boolean b) {
        String s = b ? null : "x";
        try {
            if (s == null) { throw new NullPointerException(); }
        } catch (RuntimeException e) { }
    }
    static void c4(boolean b, boolean d) {
        String s = b ? null : "x";
        if (s == null || d) throw new NullPointerException();
    }
    static void c5(boolean b) {
        String s = b ? null : "x";
        if (null == s) throw new NullPointerException();
    }
    static void c6(boolean b) {
        String s = b ? null : "x";
        if (s != null) { s.length(); } else { throw new NullPointerException(); }
    }
    static void c7(boolean b) {
        String s = b ? null : "x";
        if (s == null) throw new IllegalArgumentException();
    }
    static void c8(boolean b) {
        String s = b ? null : "x";
        if (s == null) { System.out.println(); throw new NullPointerException(); }
    }
    static void c9(boolean b) {
        String s = b ? null : "x";
        Objects.requireNonNull(s);
        if (s == null) throw new NullPointerException();
    }
    static void c10(boolean b) {
        String s = b ? null : "x";
        if (s == null) throw new NullPointerException();
        if (s == null) throw new NullPointerException();
    }
    static void c11(boolean b) {
        String s = b ? null : "x";
        if (s == null) { RuntimeException e = new NullPointerException(); throw e; }
    }
    static void c12(boolean b) {
        String s = b ? null : "x";
        if (s == null && b) throw new NullPointerException();
    }
    static void c13(boolean b) {
        String s = b ? null : "x";
        assert s != null;
        s.length();
    }
    static void c14(boolean b) {
        String s = b ? null : "x";
        if (s == null) throw new NullPointerException();
        else System.out.println();
    }
    static void c15(boolean b) {
        String s = b ? null : "x";
        try {
            if (s == null) throw new NullPointerException();
        } finally { System.out.println(); }
    }
    static int c16(boolean b) {
        String s = b ? null : "x";
        return s == null ? 0 : 1;
    }
    static void c17(boolean b) {
        String s = null;
        if (s == null) throw new NullPointerException();
    }
    static void c18(boolean b) {
        String s = b ? null : "x";
        if (s == null) throw new Error();
    }
    static void c19(boolean b) {
        String s = b ? null : "x";
        if (s == null) throw new NullPointerException() { };
    }
}
