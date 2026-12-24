package sa;

import java.sql.Connection;
import java.sql.SQLException;
import java.sql.Statement;

public class Table {
    private final Connection connection;

    public Table(Connection connection) {
        this.connection = connection;
    }

    public void clear() throws SQLException {
        try (Statement statement = connection.createStatement()) {
            statement.executeUpdate("delete from rows");
        }
    }
}
