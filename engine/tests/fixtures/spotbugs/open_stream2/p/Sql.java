package p;

import java.sql.*;
import javax.sql.DataSource;

public class Sql {
    static final String NAME = "data.bin";
    void conn(String u) throws SQLException { Connection c = DriverManager.getConnection(u); c.getAutoCommit(); }
    void connDs(DataSource d) throws SQLException { Connection c = d.getConnection(); c.getAutoCommit(); }
    void prep(Connection c) throws SQLException { PreparedStatement s = c.prepareStatement("x"); s.execute(); }
    void prepClosedConn(String u) throws SQLException { Connection c = DriverManager.getConnection(u); PreparedStatement s = c.prepareStatement("x"); s.execute(); c.close(); }
    void call(Connection c) throws SQLException { CallableStatement s = c.prepareCall("x"); s.execute(); }
    void create(Connection c) throws SQLException { Statement s = c.createStatement(); s.execute("x"); }
    void execQuery(Statement st) throws SQLException { ResultSet r = st.executeQuery("x"); r.next(); }
    void execQueryPrep(PreparedStatement st) throws SQLException { ResultSet r = st.executeQuery(); r.next(); }
    void getRs(Statement st) throws SQLException { ResultSet r = st.getResultSet(); r.next(); }
    void metaRs(Connection c) throws SQLException { ResultSet r = c.getMetaData().getTables(null, null, null, null); r.next(); }
    void closedStmt(Connection c) throws SQLException { Statement s = c.createStatement(); s.execute("x"); s.close(); }
    void closedRs(Statement st) throws SQLException { ResultSet r = st.executeQuery("x"); r.next(); r.close(); }
    void twr(Connection c) throws SQLException { try (Statement s = c.createStatement()) { s.execute("x"); } }
    void closedConnOnly(Connection c) throws SQLException { Statement s = c.createStatement(); s.execute("x"); c.close(); }
    void both(Connection c, Statement st) throws SQLException { Statement s = c.createStatement(); ResultSet r = s.executeQuery("x"); r.next(); }
    Statement ret(Connection c) throws SQLException { Statement s = c.createStatement(); return s; }
    ResultSet ret2(Statement st) throws SQLException { ResultSet r = st.executeQuery("x"); return r; }
    Connection ret3(String u) throws SQLException { return DriverManager.getConnection(u); }
    Connection ret4(String u) throws SQLException { Connection c = DriverManager.getConnection(u); return c; }
    Statement fld; 
    void store(Connection c) throws SQLException { fld = c.createStatement(); }
    void store2(Connection c) throws SQLException { Statement s = c.createStatement(); fld = s; }
    void arg(Connection c) throws SQLException { Statement s = c.createStatement(); use(s); }
    void use(Statement s) {}
    void fin(Connection c) throws SQLException { Statement s = null; try { s = c.createStatement(); s.execute("x"); } finally { if (s != null) s.close(); } }
    void rsClosedOnly(Connection c) throws SQLException { Statement s = c.createStatement(); ResultSet r = s.executeQuery("x"); r.close(); }
}
