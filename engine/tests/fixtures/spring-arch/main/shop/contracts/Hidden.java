package shop.contracts;

import java.sql.Connection;

class Hidden {
  public Connection connection() {
    return null;
  }

  public static class Nested {
    public Connection connection() {
      return null;
    }
  }
}
