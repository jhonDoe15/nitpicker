package p;

import java.io.*;
import java.sql.*;

public class T {
    private int count;
    private Statement stmt;

    void w1(File f) throws IOException {
        Reader r = new FileReader(f);
        InputStream s = new FileInputStream(f);
        for (int i = 0; i < count; i++) {
            s.close();
        }
    }

    void w2(File f) throws IOException {
        Reader r = new FileReader(f);
        InputStream s = new FileInputStream(f);
        for (int i = 0; i < count; i++) {
            count++;
        }
    }

    void w3(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        for (int i = 0; i < count; i++) {
            take(s);
        }
        s.close();
    }

    void w4(File f) throws SQLException {
        ResultSet r = stmt.executeQuery("x");
        for (int i = 0; i < count; i++) {
            takeRs(r);
        }
    }

    void w5(File f) throws IOException {
        Reader r = new FileReader(f);
        InputStream s = new FileInputStream(f);
        take(s);
        for (int i = 0; i < count; i++) {
            take(s);
        }
    }

    void w6(File f) throws IOException {
        Reader r = new FileReader(f);
        InputStream s = new FileInputStream(f);
        if (count > 1) {
            take(s);
        }
        take(s);
    }

    void w7(File f) throws IOException {
        Reader r = new FileReader(f);
        InputStream s = new FileInputStream(f);
        s.close();
        for (int i = 0; i < count; i++) {
            count++;
        }
    }

    static void take(InputStream s) {
    }

    static void takeR(Reader s) {
    }

    static void takeRs(ResultSet s) {
    }
}
