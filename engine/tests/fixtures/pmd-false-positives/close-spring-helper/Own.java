import com.acme.db.JdbcUtils;
import java.sql.Connection;
import java.sql.SQLException;
import java.sql.Statement;

class Own {
  void handedToOwnHelper(Connection shared) throws SQLException {
    Statement statement = shared.createStatement();
    try {
      statement.execute("x");
    } finally {
      JdbcUtils.closeStatement(statement);
    }
  }
}
