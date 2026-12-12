package shop.contracts;

import java.sql.Connection;

public enum Mode {
  ON;

  public Connection connection() {
    return null;
  }

  public static Mode pick(Connection connection) {
    return ON;
  }
}
