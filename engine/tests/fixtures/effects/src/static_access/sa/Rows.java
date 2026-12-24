package sa;

import java.sql.Connection;
import java.sql.DriverManager;
import java.sql.SQLException;
import java.sql.Statement;

public final class Rows {
    private static Connection connection;

    private Rows() {}

    private static Connection open() throws SQLException {
        if (connection == null) {
            connection = DriverManager.getConnection("jdbc:h2:mem:rows");
        }
        return connection;
    }

    public static void clear() throws SQLException {
        try (Statement statement = open().createStatement()) {
            statement.executeUpdate("delete from rows");
        }
    }
}
