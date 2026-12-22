import java.sql.*;
class Postfix {
    void access(ResultSet rows) throws SQLException {
        int index = 0;
        rows.getInt(index++);
        rows.getInt(index++);
        int other = 0;
        rows.getInt(++other);
    }
}
