package p;

import java.sql.*;

public class R {
    private Connection conn;
    private int count;

    void setCount(int count) {
        this.count = count;
    }

    Object[] t01() throws SQLException {
        PreparedStatement prep = conn.prepareStatement("x");
        setKey(prep);
        MyRs rs = (MyRs) prep.executeQuery();
        if (!rs.next()) {
            throw new IllegalStateException();
        }
        Object[] row = new Object[count];
        for (int i = 0; i < count; i++) {
            row[i] = read(rs, i);
        }
        return row;
    }

    Object[] t02() throws SQLException {
        PreparedStatement prep = conn.prepareStatement("x");
        ResultSet rs = prep.executeQuery();
        Object[] row = new Object[count];
        return row;
    }

    Object t03() throws SQLException {
        PreparedStatement prep = conn.prepareStatement("x");
        MyRs rs = (MyRs) prep.executeQuery();
        return rs;
    }

    void t04() throws SQLException {
        PreparedStatement prep = conn.prepareStatement("x");
        MyRs rs = (MyRs) prep.executeQuery();
    }

    void t05() throws SQLException {
        PreparedStatement prep = conn.prepareStatement("x");
        setKey(prep);
    }

    void t06() throws SQLException {
        PreparedStatement prep = conn.prepareStatement("x");
        ResultSet rs = prep.executeQuery();
        read(rs, 1);
    }

    void t07() throws SQLException {
        PreparedStatement prep = conn.prepareStatement("x");
        ResultSet rs = prep.executeQuery();
        if (!rs.next()) {
            throw new IllegalStateException();
        }
    }

    private void setKey(PreparedStatement prep) throws SQLException {
        prep.setInt(1, 1);
    }

    static Object read(ResultSet rs, int i) {
        return null;
    }
}
