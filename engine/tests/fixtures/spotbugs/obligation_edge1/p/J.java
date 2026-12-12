package p;

import java.io.*;
import java.sql.*;

public class J {
    private InputStream in;

    void n01(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        s.close();
    }

    void n02(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        sThrows(s);
    }

    void n03(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        sIn(null);
    }

    void n04(Connection c) throws SQLException {
        Statement s = c.createStatement();
        sAuto(s);
    }

    void n05(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        if (in != null) {
            return;
        }
        s.close();
    }

    void n06(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        if (get() == null) {
            return;
        }
        s.close();
    }

    void n07(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        try {
            s.read();
        } catch (IOException e) {
            throw e;
        }
        s.close();
    }

    void n08(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        try {
            s.read();
        } catch (Exception e) {
            return;
        }
        s.close();
    }

    void n09(File f) {
        try {
            InputStream s = new FileInputStream(f);
            s.read();
            s.close();
        } catch (IOException e) {
            e.printStackTrace();
        }
    }

    void n10(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        Runnable r = () -> {
            try {
                s.close();
            } catch (IOException e) {
                throw new UncheckedIOException(e);
            }
        };
    }

    void n11(File f) throws IOException {
        Runnable r = () -> {
            try {
                InputStream s = new FileInputStream(f);
                s.read();
            } catch (IOException e) {
                throw new UncheckedIOException(e);
            }
        };
        r.run();
    }

    void n12(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        Object o = new Object();
        synchronized (o) {
            s.close();
        }
    }

    void n13(File f) throws IOException {
        MyIn s = new MyIn(f);
        s.close();
    }

    void n14(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        s.read();
        sThrows(s);
    }

    InputStream get() {
        return in;
    }

    static void sThrows(InputStream s) throws IOException {
    }

    static void sIn(InputStream s) {
    }

    static void sAuto(AutoCloseable s) {
    }
}
