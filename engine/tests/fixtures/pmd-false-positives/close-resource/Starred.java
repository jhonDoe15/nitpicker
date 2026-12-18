import static org.mockito.Mockito.*;

import java.sql.Connection;
import java.sql.SQLException;

// An unqualified mock under an on-demand static import: any single-static import of another class's mock would bind
// the call there instead, so only Mockito.mock or a single-static import of it counts. The local stays reported.
final class Starred {
  int starredMock() throws SQLException {
    Connection c = mock(Connection.class);
    return c.getTransactionIsolation();
  }
}
