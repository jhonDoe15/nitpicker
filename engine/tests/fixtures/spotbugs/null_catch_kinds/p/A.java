package p;

import java.io.*;
import java.util.*;

public class A {
    int t1(String s) {
        try {
            if (s == null) { System.out.println("n"); }
            return s.length();
        } catch (RuntimeException e) {
            return 0;
        }
    }

    int t2(String s) {
        try {
            if (s == null) { System.out.println("n"); }
            return s.length();
        } catch (Throwable e) {
            return 0;
        }
    }

    int t3(String s) {
        try {
            if (s == null) { System.out.println("n"); }
            return s.length();
        } catch (IllegalStateException | NullPointerException e) {
            return 0;
        }
    }

    int t4(String s) {
        try {
            if (s == null) { System.out.println("n"); }
            return s.length();
        } catch (IllegalStateException e) {
            return 0;
        }
    }

    int t5(String s) {
        try {
            if (s == null) { System.out.println("n"); }
            return s.length();
        } catch (java.lang.NullPointerException e) {
            return 0;
        }
    }

    int t6(String s) {
        try {
            if (s == null) { System.out.println("n"); }
            return s.length();
        } finally {
            System.out.println();
        }
    }

    int t7(String s) {
        try {
            if (s == null) { System.out.println("n"); }
        } catch (NullPointerException e) {
            return 0;
        }
        return s.length();
    }

    int t8(String s) {
        try (StringReader r = new StringReader("x")) {
            if (s == null) { System.out.println("n"); }
            return s.length();
        } catch (Exception e) {
            return 0;
        }
    }

    int t9(String s) {
        try {
            if (s == null) { System.out.println("n"); }
            new FileReader("x");
            return s.length();
        } catch (IOException e) {
            return 0;
        } catch (Exception e) {
            return 1;
        }
    }

    int t10(String s) throws IOException {
        try {
            if (s == null) { System.out.println("n"); }
            return s.length();
        } catch (Error e) {
            return 0;
        }
    }

    int t11(String s) {
        try {
            Runnable r = () -> System.out.println(s.length());
            if (s == null) { System.out.println("n"); }
            return s.hashCode();
        } catch (NullPointerException e) {
            return 0;
        }
    }

    int t12(String s) {
        try {
            if (s == null) { System.out.println("n"); }
            try {
                return s.length();
            } finally {
                System.out.println();
            }
        } catch (NullPointerException e) {
            return 0;
        }
    }
}
