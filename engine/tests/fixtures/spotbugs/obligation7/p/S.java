package p;

import java.io.*;
import java.sql.*;

public class S {
    private Connection conn;
    private int count;
    private Statement stmt;

    void u1() throws SQLException {
        PreparedStatement prep = conn.prepareStatement("x");
        ResultSet rs = prep.executeQuery();
        for (int i = 0; i < count; i++) {
            read(rs, i);
        }
    }

    void u2(File f) throws SQLException {
        ResultSet s = stmt.executeQuery("x");
        for (int i = 0; i < count; i++) {
            takeRs(s);
        }
    }

    void u3(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        for (int i = 0; i < count; i++) {
            s.close();
        }
    }

    void u4(File f) throws IOException, SQLException {
        ResultSet s = stmt.executeQuery("x");
        Statement r = conn.createStatement();
        for (int i = 0; i < count; i++) {
            takeRs(s);
        }
    }

    void u5(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        take(s);
        take(s);
    }

    void u6(File f) throws IOException {
        Reader r = new FileReader(f);
        InputStream s = new FileInputStream(f);
        take(s);
        take(s);
    }

    void u7(File f) throws IOException {
        Reader r = new FileReader(f);
        InputStream s = new FileInputStream(f);
        s.close();
        s.close();
    }

    static Object read(ResultSet rs, int i) {
        System.out.println(i);
        return null;
    }

    static void take(InputStream s) {
    }

    static void takeRs(ResultSet s) {
    }
}
