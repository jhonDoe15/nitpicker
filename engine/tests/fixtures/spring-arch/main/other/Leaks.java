package other;

import java.sql.Connection;

public class Leaks {
  public Connection connection() {
    return null;
  }
}
