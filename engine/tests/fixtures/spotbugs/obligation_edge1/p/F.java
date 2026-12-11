package p;

import java.io.*;
import java.sql.*;

public class F {
    private Object field;
    private InputStream inField;

    InputStream h01(File f, InputStream o) throws IOException {
        InputStream s = new FileInputStream(f);
        return o;
    }

    Object h02(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        return "x";
    }

    InputStream h03(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        return null;
    }

    void h04(File f, InputStream o) throws IOException {
        InputStream s = new FileInputStream(f);
        inField = o;
    }

    void h05(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        field = "x";
    }

    void h06(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        if (s == null) {
            return;
        }
    }

    void h07(File f, InputStream o) throws IOException {
        InputStream s = new FileInputStream(f);
        if (o == null) {
            return;
        }
        o.read();
    }

    void h08(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        throw new RuntimeException();
    }

    void h09(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        mayThrow();
        s.close();
    }

    void h10(File f) throws IOException {
        InputStream a = new FileInputStream(f);
        InputStream b = new FileInputStream(f);
        b.close();
        a.close();
    }

    void h11(File f) throws IOException {
        InputStream a = new FileInputStream(f);
        OutputStream b = new FileOutputStream(f);
        a.close();
        b.close();
    }

    void h12(Connection c) throws SQLException {
        Statement s = c.createStatement();
        ResultSet r = s.executeQuery("x");
        s.close();
    }

    void h13(Connection c) throws SQLException {
        Statement s = c.createStatement();
        ResultSet r = s.executeQuery("x");
        r.close();
    }

    void h14(Connection c) throws SQLException {
        Statement s = c.createStatement();
        iStmt(s);
    }

    void h15(Statement st) throws SQLException {
        ResultSet r = st.executeQuery("x");
        iRs(r);
    }

    void h16(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        try {
            s.read();
        } catch (IOException e) {
            throw new RuntimeException(e);
        } finally {
            s.close();
        }
    }

    void h17(File f) throws Exception {
        InputStream s = new FileInputStream(f);
        mayThrowAny();
        s.close();
    }

    void h18(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        try {
            s.read();
        } catch (RuntimeException e) {
            return;
        }
        s.close();
    }

    void h19(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        if (s != null) {
            s.read();
        }
    }

    void h20(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        throw new IOException();
    }

    void h21(File f, Statement st) throws SQLException, IOException {
        InputStream s = new FileInputStream(f);
        ResultSet r = st.executeQuery("x");
        r.close();
        s.close();
    }

    void h22(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        try {
            s.read();
        } finally {
            s.close();
        }
        InputStream t = new FileInputStream(f);
        t.read();
    }

    static void mayThrow() throws IOException {
    }

    static void mayThrowAny() throws Exception {
    }

    void iStmt(Statement s) {
    }

    void iRs(ResultSet r) {
    }
}
