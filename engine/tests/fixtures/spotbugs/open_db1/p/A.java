package p;

import java.sql.*;

public class A {
    void connection(String url) throws SQLException {
        Connection c = DriverManager.getConnection(url);
        c.getAutoCommit();
    }

    void statement(String url) throws SQLException {
        Connection c = DriverManager.getConnection(url);
        Statement s = c.createStatement();
        s.close();
        c.close();
    }

    void statementOnly(String url) throws SQLException {
        Connection c = DriverManager.getConnection(url);
        Statement s = c.createStatement();
        c.close();
    }

    void prepared(Connection c) throws SQLException {
        PreparedStatement s = c.prepareStatement("select 1");
        s.execute();
    }

    void parameter(Connection c) throws SQLException {
        Statement s = c.createStatement();
        s.execute("select 1");
    }

    void resultSet(Connection c) throws SQLException {
        Statement s = c.createStatement();
        ResultSet r = s.executeQuery("select 1");
        r.next();
        s.close();
    }

    void closedAll(String url) throws SQLException {
        Connection c = DriverManager.getConnection(url);
        try {
            c.getAutoCommit();
        } finally {
            c.close();
        }
    }
}
