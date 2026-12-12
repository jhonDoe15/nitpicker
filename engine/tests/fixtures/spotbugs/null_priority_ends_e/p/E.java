package p;
import java.io.*;
public class E {
    static void use(String s) { s.length(); }
    static void e1(File f) {
        File[] a = f.listFiles();
        try { System.out.println(a.length); } catch (IllegalStateException x) { }
    }
    static void e2(File f) {
        File[] a = f.listFiles();
        try { System.out.println(a.length); } catch (NullPointerException x) { }
    }
    static void e3(File f) {
        File[] a = f.listFiles();
        try { System.out.println(a.length); } finally { System.out.println(); }
    }
    static void e4(File f) {
        File[] a = f.listFiles();
        System.out.println(a.length);
        throw new IllegalStateException();
    }
    static void e5(boolean b) {
        String s = b ? null : "x";
        try { use(s); } catch (NullPointerException x) { }
    }
    static void e6(boolean b) {
        String s = b ? null : "x";
        use(s);
        throw new IllegalStateException();
    }
    static void e7(boolean b) {
        String s = b ? null : "x";
        try { use(s); } finally { System.out.println(); }
    }
    static void e8(File f) {
        File[] a = f.listFiles();
        System.out.println(a.length);
        while (true) { }
    }
    static void e9(boolean b) {
        String s = b ? null : "x";
        try { use(s); } catch (Exception x) { }
    }
    static void e10(File f) {
        File[] a = f.listFiles();
        try {
            try { System.out.println(a.length); } finally { }
        } catch (NullPointerException x) { }
    }
    static void e11(boolean b) {
        String s = b ? null : "x";
        try (StringReader r = new StringReader("")) {
            try { s.length(); } catch (IllegalStateException x) { }
        }
    }
    static void e12(boolean b) {
        String s = b ? null : "x";
        try {
            try { s.length(); } catch (IllegalStateException x) { }
        } finally { }
    }
    static void e13(boolean b) {
        String s = b ? null : "x";
        try {
            try { s.length(); } finally { }
        } catch (IllegalStateException x) { }
    }
}
