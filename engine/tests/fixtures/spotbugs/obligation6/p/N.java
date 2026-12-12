package p;

import java.io.*;
import java.sql.*;

public class N {
    private MyConn mine;
    private MyStmt mineStmt;
    private Connection conn;
    private Statement stmt;

    void r01() throws SQLException {
        Statement s = mine.createStatement();
        s.execute("x");
    }

    void r02() throws SQLException {
        ResultSet r = mineStmt.executeQuery("x");
        r.next();
    }

    ResultSet r03() throws SQLException {
        Statement s = conn.createStatement();
        return s.executeQuery("x");
    }

    InputStream r04(File f) throws SQLException, IOException {
        Statement s = conn.createStatement();
        return new FileInputStream(f);
    }

    ResultSet r05(ResultSet given) throws SQLException {
        Statement s = conn.createStatement();
        return given;
    }

    Statement r06(File f) throws SQLException, IOException {
        InputStream in = new FileInputStream(f);
        return conn.createStatement();
    }

    void r07() throws SQLException {
        try (Statement s = conn.createStatement()) {
            ResultSet r = s.executeQuery("x");
            r.next();
        }
    }

    void r08(File f) throws IOException {
        try (InputStream b = new ByteArrayInputStream(new byte[1])) {
            InputStream s = new FileInputStream(f);
            s.read();
        }
    }

    void r09(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        try (InputStream b = new ByteArrayInputStream(new byte[1])) {
            b.read();
        }
    }

    InputStream r10(File f) throws IOException {
        Reader r = new FileReader(f);
        return new ByteArrayInputStream(new byte[1]);
    }

    void r11() throws SQLException {
        ResultSet p = stmt.executeQuery("x");
        Runnable run = new Runnable() {
            @Override
            public void run() {
                System.out.println(p);
            }
        };
    }

    void r12(File f) throws SQLException {
        ResultSet s = stmt.executeQuery("x");
        class Local {
            void go() {
                System.out.println(s);
            }
        }
        new Local().go();
    }

    void r13() throws SQLException {
        try (Statement s = conn.createStatement(); ResultSet r = s.executeQuery("x")) {
            r.next();
        }
    }
}
