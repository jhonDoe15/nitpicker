package p;

import java.sql.*;
import javax.sql.DataSource;
import java.util.*;

public class Db {
    static final String NAME = "data.bin";
    Connection fc;
    DataSource ds;
    Connection conn() { return null; }
    void leakBoth(String u) throws SQLException {
        Connection c = DriverManager.getConnection(u);
        Statement s = c.createStatement();
        s.execute("x");
    }
    void leakStmtOnly(String u) throws SQLException {
        Connection c = DriverManager.getConnection(u);
        Statement s = c.createStatement();
        s.execute("x");
        c.close();
    }
    void leakConnOnly(String u) throws SQLException {
        Connection c = DriverManager.getConnection(u);
        Statement s = c.createStatement();
        s.execute("x");
        s.close();
    }
    void closedAll(String u) throws SQLException {
        Connection c = DriverManager.getConnection(u);
        Statement s = c.createStatement();
        s.execute("x");
        s.close();
        c.close();
    }
    void rsFromLocal(String u) throws SQLException {
        Connection c = DriverManager.getConnection(u);
        Statement s = c.createStatement();
        ResultSet r = s.executeQuery("x");
        r.next();
        r.close();
        s.close();
        c.close();
    }
    void rsLeak(String u) throws SQLException {
        Connection c = DriverManager.getConnection(u);
        Statement s = c.createStatement();
        ResultSet r = s.executeQuery("x");
        r.next();
        s.close();
        c.close();
    }
    void rsLeakStmtParam(Connection c) throws SQLException {
        Statement s = c.createStatement();
        ResultSet r = s.executeQuery("x");
        r.next();
        s.close();
    }
    void fromField() throws SQLException { Statement s = fc.createStatement(); s.execute("x"); }
    void fromCall() throws SQLException { Statement s = conn().createStatement(); s.execute("x"); }
    void fromCallLocal() throws SQLException { Connection c = conn(); Statement s = c.createStatement(); s.execute("x"); }
    void fromParamLocal(Connection p) throws SQLException { Connection c = p; Statement s = c.createStatement(); s.execute("x"); }
    void fromDs() throws SQLException { Statement s = ds.getConnection().createStatement(); s.execute("x"); }
    void fromDsLocal() throws SQLException { Connection c = ds.getConnection(); Statement s = c.createStatement(); s.execute("x"); c.close(); }
    void prepLocal(String u) throws SQLException { Connection c = DriverManager.getConnection(u); PreparedStatement s = c.prepareStatement("x"); s.execute(); c.close(); }
    void callLocal(String u) throws SQLException { Connection c = DriverManager.getConnection(u); CallableStatement s = c.prepareCall("x"); s.execute(); c.close(); }
    void execQLocal(String u) throws SQLException { Connection c = DriverManager.getConnection(u); PreparedStatement s = c.prepareStatement("x"); ResultSet r = s.executeQuery(); r.next(); s.close(); c.close(); }
    void metaLocal(String u) throws SQLException { Connection c = DriverManager.getConnection(u); ResultSet r = c.getMetaData().getTables(null, null, null, null); r.next(); c.close(); }
    void getRsLocal(String u) throws SQLException { Connection c = DriverManager.getConnection(u); Statement s = c.createStatement(); ResultSet r = s.getResultSet(); r.next(); s.close(); c.close(); }
    void createStmtDs(String u) throws SQLException { Connection c = DriverManager.getConnection(u); Statement s = c.createStatement(1, 2); s.execute("x"); c.close(); }
    void stmtFromParamStmt(Statement p) throws SQLException { ResultSet r = p.executeQuery("x"); r.next(); }
    void conn2(String u, String v) throws SQLException { Connection c = DriverManager.getConnection(u); Connection d = DriverManager.getConnection(v); c.close(); }
    void connWithProps(String u, Properties p) throws SQLException { Connection c = DriverManager.getConnection(u, p); c.hashCode(); }
    void connUserPw(String u) throws SQLException { Connection c = DriverManager.getConnection(u, "a", "b"); c.hashCode(); }
    void dsUser() throws SQLException { Connection c = ds.getConnection("a", "b"); c.hashCode(); }
    Connection retConn(String u) throws SQLException { Connection c = DriverManager.getConnection(u); return c; }
    void fieldConn(String u) throws SQLException { fc = DriverManager.getConnection(u); }
    void useConn(String u) throws SQLException { Connection c = DriverManager.getConnection(u); consume(c); }
    void consume(Connection c) {}
    void twrConn(String u) throws SQLException { try (Connection c = DriverManager.getConnection(u); Statement s = c.createStatement()) { s.execute("x"); } }
    void twrStmt(String u) throws SQLException { Connection c = DriverManager.getConnection(u); try (Statement s = c.createStatement()) { s.execute("x"); } c.close(); }
    void finallyClose(String u) throws SQLException {
        Connection c = null;
        Statement s = null;
        try {
            c = DriverManager.getConnection(u);
            s = c.createStatement();
            s.execute("x");
        } finally {
            if (s != null) s.close();
            if (c != null) c.close();
        }
    }
    void finallyCloseConnOnly(String u) throws SQLException {
        Connection c = null;
        Statement s = null;
        try {
            c = DriverManager.getConnection(u);
            s = c.createStatement();
            s.execute("x");
        } finally {
            if (c != null) c.close();
        }
    }
    void leakConnSql(String u) throws SQLException {
        Connection c = DriverManager.getConnection(u);
        c.getAutoCommit();
    }
    void leakStmtSwallow(String u) {
        try {
            Connection c = DriverManager.getConnection(u);
            Statement s = c.createStatement();
            s.execute("x");
            s.close();
            c.close();
        } catch (SQLException e) { }
    }
    void twoStmts(String u) throws SQLException {
        Connection c = DriverManager.getConnection(u);
        Statement s = c.createStatement();
        Statement t = c.createStatement();
        s.execute("x"); t.execute("x");
        c.close();
    }
    void stmtPrepStmt(String u) throws SQLException {
        Connection c = DriverManager.getConnection(u);
        Statement s = c.createStatement();
        PreparedStatement t = c.prepareStatement("x");
        s.execute("x"); t.execute();
        c.close();
    }
}
