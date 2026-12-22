import java.sql.*;
class Jdbc {
    void access(ResultSet rows, PreparedStatement query, CallableStatement call) throws SQLException {
        rows.getInt(0); rows.getString(0);
        rows.getObject(0, String.class);
        rows.updateInt(0, 1);
        query.setString(0, "value");
        int index = 0;
        rows.getLong(index);
        query.setObject(1 - 1, "value", Types.VARCHAR);
        rows.getString("0");
        rows.getInt(1);
        rows.updateInt(1, 0);
        query.setInt(1, 0);
        query.setFetchSize(0);
        query.setNull(0, Types.INTEGER);
        rows.updateNull(0);
        rows.getNString(0);
        call.setInt(0, 1);
        call.getInt(0);
        index++;
        rows.getLong(index);
        for (int i = 0; i < 5; i++) rows.getInt(i);
        for (int j = 0; j < 2; j++) query.setInt(j, 1);
        int k = 0;
        while (k < 2) {
            rows.getInt(k);
            k++;
        }
    }
}
