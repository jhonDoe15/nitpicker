package p;

import java.io.*;
import java.util.*;

public class A {
    Object lock = new Object();

    int u1(String s) {
        try {
            if (s == null) { System.out.println("n"); }
            return s.length();
        } catch (IllegalStateException e) {
            return 0;
        } finally {
            System.out.println();
        }
    }

    int u2(String s) {
        synchronized (lock) {
            if (s == null) { System.out.println("n"); }
            return s.length();
        }
    }

    int u3(String s) {
        if (s == null) { System.out.println("n"); }
        try {
            return s.length();
        } finally {
            System.out.println();
        }
    }


    int u5(String s) {
        try {
            System.out.println();
        } catch (Exception e) {
            if (s == null) { System.out.println("n"); }
            return s.length();
        }
        return 1;
    }

    int u6(String s) {
        try (StringReader r = new StringReader("x")) {
            if (s == null) { System.out.println("n"); }
            return s.length();
        }
    }

    int u7(String s) {
        try {
            String t = null;
            return t.length();
        } catch (NullPointerException e) {
            return 0;
        }
    }

    int u8(String s) {
        try {
            String t = s == null ? null : "a";
            return t.length();
        } catch (NullPointerException e) {
            return 0;
        }
    }

    int u9(String s) {
        try {
            if (s == null) { System.out.println("n"); }
            return s.length();
        } catch (NullPointerException e) {
            return 0;
        } catch (RuntimeException e) {
            return 1;
        }
    }

    int u10(String s) {
        try {
            if (s == null) { System.out.println("n"); }
            return s.length();
        } catch (RuntimeException e) {
            return 1;
        } catch (Error e) {
            return 2;
        }
    }

    int u11(String s) {
        return new Object() {
            int g() {
                try {
                    if (s == null) { System.out.println("n"); }
                    return s.length();
                } catch (NullPointerException e) { return 0; }
            }
        }.g();
    }

    int u12(String s) {
        try {
            if (s == null) { System.out.println("n"); }
            return s.length();
        } catch (Exception e) {
            return 1;
        } finally {
            System.out.println();
        }
    }
}
