import java.sql.Connection;
import java.sql.SQLException;
import java.sql.Statement;
import org.springframework.jdbc.support.JdbcUtils;

class Helpers {
  void closedInFinally(Connection shared) throws SQLException {
    Statement statement = shared.createStatement();
    try {
      statement.execute("x");
    } finally {
      JdbcUtils.closeStatement(statement);
    }
  }

  void closedOutsideFinally(Connection shared) throws SQLException {
    Statement outside = shared.createStatement();
    outside.execute("x");
    JdbcUtils.closeStatement(outside);
  }
}
