package sa;

import java.sql.SQLException;

public class RowStore implements Store {
    @Override
    public void wipe() throws SQLException {
        Rows.clear();
    }
}
