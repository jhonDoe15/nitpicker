package p;

import java.io.*;
import java.util.*;

public class B {
    private Object o;
    private static InputStream shared;

    void d01(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        Objects.requireNonNull(s);
    }

    void d02(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        Other.take(s);
    }

    void d03(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        new Other().keep(s);
    }

    void d04(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        takeObject(s);
    }

    void d05(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        keepObject(s);
    }

    void d06(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        shared = s;
    }

    void d07(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        o = s;
    }

    Object d08(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        return s;
    }

    void d09(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        Closeable c = s;
        c.close();
    }

    void d10(File f) throws IOException {
        FileInputStream s = new FileInputStream(f);
        s.close();
    }

    void d11(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        ((Closeable) s).close();
    }

    void d12(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        AutoCloseable c = s;
        try {
            c.close();
        } catch (Exception e) {
            throw new IOException(e);
        }
    }

    void d13(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        closeIt(s);
    }

    void d14(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        String.valueOf(s);
    }

    void d15(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        new Object() {
            void x() {
            }
        }.x();
        s.close();
    }

    void d16(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        new ArrayList<>(Collections.singleton(s));
    }

    void d17(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        new StringBuilder().append(s);
    }

    void d18(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        Other.takeObject(s);
    }

    void d19(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        new Other().keepObject(s);
    }

    void d20(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        BufferedInputStream b = new BufferedInputStream(s);
        b.read();
    }

    void d21(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        s.read();
        new BufferedInputStream(s).close();
    }

    void d22(File f) throws IOException {
        Reader r = new FileReader(f);
        Other.list.add(r);
    }

    static void takeObject(Object x) {
    }

    void keepObject(Object x) {
    }

    static void closeIt(Closeable c) throws IOException {
        c.close();
    }
}
