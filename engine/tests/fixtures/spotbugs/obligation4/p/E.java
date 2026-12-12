package p;

import java.io.*;
import java.sql.*;

public class E {
    private InputStream field;

    void g01(File f, InputStream other) throws IOException {
        InputStream s = new FileInputStream(f);
        other.close();
    }

    void g02(File f) throws IOException {
        InputStream a = new FileInputStream(f);
        InputStream b = new FileInputStream(f);
        a.close();
    }

    void g03(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        field.close();
    }

    void g04(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        sNone();
    }

    void g05(File f, InputStream other) throws IOException {
        InputStream s = new FileInputStream(f);
        sIn(other);
    }

    void g06(File f, Reader other) throws IOException {
        InputStream s = new FileInputStream(f);
        sClo(other);
    }

    void g07(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        Reader r = new FileReader(f);
        sClo(s);
    }

    void g08(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        s.close();
        s.close();
    }

    void g09(File f, boolean b) throws IOException {
        InputStream s = new FileInputStream(f);
        if (b) {
            s.close();
        }
    }

    void g10(File f, int n) throws IOException {
        for (int i = 0; i < n; i++) {
            InputStream s = new FileInputStream(f);
            s.close();
        }
    }

    void g11(File f, int n) throws IOException {
        for (int i = 0; i < n; i++) {
            InputStream s = new FileInputStream(f);
        }
    }

    void g12(File f, Reader other) throws IOException {
        Reader r = new FileReader(f);
        other.close();
    }

    void g13(File f, Writer other) throws IOException {
        InputStream s = new FileInputStream(f);
        other.close();
    }

    void g14(Connection c, Statement other) throws SQLException {
        Statement s = c.createStatement();
        other.close();
    }

    void g15(Connection c) throws SQLException {
        Statement s = c.createStatement();
        sStmt(s);
    }

    void g16(Connection c) throws SQLException {
        Statement s = c.createStatement();
        new HStmt(s);
    }

    void g17(Connection c) throws SQLException {
        Statement s = c.createStatement();
        c.close();
    }

    void g18(Statement st) throws SQLException {
        ResultSet r = st.executeQuery("x");
        st.close();
    }

    void g19(Statement st, ResultSet other) throws SQLException {
        ResultSet r = st.executeQuery("x");
        other.close();
    }

    void g20(File f) throws IOException {
        FileInputStream s = new FileInputStream(f);
        FileInputStream t = s;
        t.close();
    }

    void g21(File f, int n) throws IOException {
        InputStream s = new FileInputStream(f);
        for (int i = 0; i < n; i++) {
            s.read();
        }
        s.close();
    }

    static void sNone() {
    }

    static void sIn(InputStream x) {
    }

    static void sClo(Closeable x) {
    }

    static void sStmt(Statement x) {
    }

    static class HStmt {
        HStmt(Statement s) {
        }
    }
}
