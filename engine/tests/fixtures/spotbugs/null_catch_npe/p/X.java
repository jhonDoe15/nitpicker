package p;

import java.io.*;

public class X {
    static int d(String s) { return s.length(); }
    void log(Object o) {}
    int f1(String s) {
        try {
            if (s == null) { log(1); }
            return s.length();
        } finally {
            log(2);
        }
    }
    int f5(String s) {
        try (StringReader r = new StringReader("x")) {
            if (s == null) { log(1); }
            return s.length();
        } catch (IllegalStateException e) {
            return 0;
        }
    }
    int f7(String s) {
        try {
            try {
                if (s == null) { log(1); }
                return s.length();
            } catch (IllegalStateException e) {
                return 0;
            }
        } finally {
            log(2);
        }
    }
    int f8(String s) {
        try {
            try {
                if (s == null) { log(1); }
                return s.length();
            } finally {
                log(3);
            }
        } catch (IllegalStateException e) {
            return 0;
        }
    }
    int f10(String s) {
        try {
            if (s == null) { log(1); }
            return s.length();
        } catch (IllegalStateException | IllegalArgumentException | ArithmeticException e) {
            return 0;
        } catch (RuntimeException e) {
            return 0;
        }
    }
    int f11(String s) {
        try {
            if (s == null) { log(1); }
            return s.length();
        } catch (IllegalArgumentException e) {
            return 0;
        } catch (Error e) {
            return 1;
        }
    }
    int f12(String s) {
        try {
            if (s == null) { log(1); }
            return s.length();
        } catch (ArithmeticException e) {
            return 0;
        } finally {
            log(2);
        }
    }
    int f13(String s) throws IOException {
        try (StringReader r = new StringReader("x")) {
            if (s == null) { log(1); }
            return s.length();
        } finally {
            log(2);
        }
    }
    int n1(File f) {
        File[] fs = f.listFiles();
        try {
            return fs.length;
        } catch (NullPointerException e) {
            return 0;
        }
    }
    int n2(String s) {
        if (s == null) { log(1); }
        try {
            return d(s);
        } catch (NullPointerException e) {
            return 0;
        }
    }
    int n3(String s) {
        try {
            if (s == null) { log(1); }
            return s.length();
        } catch (NullPointerException | IllegalStateException e) {
            return 0;
        }
    }
    int n6(String s) {
        try {
            log(1);
        } catch (NullPointerException e) {
            if (s == null) { log(1); }
            return s.length();
        }
        return 0;
    }
    int n8(String s) {
        if (s == null) { log(1); }
        try {
            log(1);
        } catch (NullPointerException e) {
            return 0;
        }
        return s.length();
    }
    int n9(String s) {
        try {
            if (s == null) { log(1); }
            synchronized (this) { return s.length(); }
        } catch (NullPointerException e) {
            return 0;
        }
    }
    int n10(String s) {
        try {
            if (s == null) { log(1); }
            return s.length();
        } catch (IllegalStateException e) {
            return 0;
        } catch (NullPointerException e) {
            return 1;
        }
    }
    int n11(String s) {
        if (s == null) { log(1); }
        try {
            return d(s);
        } catch (RuntimeException e) {
            return 0;
        }
    }
    int n12(File f) {
        File[] fs = f.listFiles();
        try {
            return fs.length;
        } catch (RuntimeException e) {
            return 0;
        }
    }
}
