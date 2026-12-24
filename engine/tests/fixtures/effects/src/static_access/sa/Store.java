package sa;

import java.sql.SQLException;

public interface Store {
    void wipe() throws SQLException;
}
