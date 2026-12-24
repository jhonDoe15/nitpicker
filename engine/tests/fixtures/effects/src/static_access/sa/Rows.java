package sa;

import java.sql.Connection;
import java.sql.SQLException;
import java.sql.Statement;

public final class Rows {
    private static Connection connection;

    private Rows() {}

    public static void use(Connection handed) {
        connection = handed;
    }

    public static void clear() throws SQLException {
        try (Statement statement = connection.createStatement()) {
            statement.executeUpdate("delete from rows");
        }
    }
}
