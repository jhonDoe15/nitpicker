package p;

import java.io.*;
import java.sql.*;

public class Q {
    private Connection conn;
    private ResultSet kept;
    private Statement keptStmt;

    void s01(ResultSet given) throws SQLException {
        Statement s = conn.createStatement();
        kept = given;
    }

    void s02(ResultSet given) throws SQLException {
        Statement s = conn.createStatement();
        take(given);
    }

    void s03(ResultSet given) throws SQLException {
        Statement s = conn.createStatement();
        if (given == null) {
            return;
        }
        s.close();
    }

    void s04(ResultSet given) throws SQLException {
        Statement s = conn.createStatement();
        new Holder(given);
    }

    void s05(Statement given, Statement other) throws SQLException {
        ResultSet r = given.executeQuery("x");
        keptStmt = other;
    }

    void s06(ResultSet given) throws SQLException {
        Statement s = conn.createStatement();
        ResultSet r = s.executeQuery("x");
        take(given);
    }

    void s07(ResultSet given) throws SQLException {
        Statement a = conn.createStatement();
        Statement b = conn.createStatement();
        take(given);
    }

    void s08(File f, ResultSet given) throws SQLException, IOException {
        InputStream s = new FileInputStream(f);
        take(given);
    }

    static void take(ResultSet r) {
    }

    static class Holder {
        Holder(ResultSet r) {
        }
    }
}
