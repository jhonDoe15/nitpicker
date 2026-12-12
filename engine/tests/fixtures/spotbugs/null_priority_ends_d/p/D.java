package p;
import java.io.*;
public class D {
    static void d1(boolean b) {
        String s = b ? null : "x";
        try {
            if (s == null) throw new NullPointerException();
        } catch (Exception e) { }
    }
    static void d2(boolean b) {
        String s = b ? null : "x";
        try {
            if (s == null) throw new NullPointerException();
        } catch (Throwable e) { }
    }
    static void d3(boolean b) {
        String s = b ? null : "x";
        try {
            if (s == null) throw new NullPointerException();
        } catch (IllegalStateException e) { }
    }
    static void d4(boolean b) throws IOException {
        String s = b ? null : "x";
        try (StringReader r = new StringReader("")) {
            if (s == null) throw new NullPointerException();
        }
    }
    static void d5(boolean b) {
        String s = b ? null : "x";
        try {
            System.out.println();
        } finally {
            if (s == null) throw new NullPointerException();
        }
    }
    static void d6(boolean b) {
        String s = b ? null : "x";
        if (s == null) throw new NullPointerException();
        while (true) { }
    }
    static void d7(boolean b) {
        String s = b ? null : "x";
        if (s == null) throw new NullPointerException();
        throw new RuntimeException();
    }
    static void d8(boolean b) {
        String s = b ? null : "x";
        try {
            if (s == null) throw new NullPointerException();
        } catch (IllegalStateException e) { } finally { System.out.println(); }
    }
    static void d9(boolean b) {
        String s = b ? null : "x";
        try {
            System.out.println();
        } finally {
            s.length();
        }
    }
}
