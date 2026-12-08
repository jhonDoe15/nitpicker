package shop.contracts;

import java.sql.Connection;

public class Store {
  public static final Companion Companion = new Companion();

  public Connection connection() {
    return null;
  }

  public static final class Companion {
    public Store of(Connection connection) {
      return null;
    }

    public Connection raw(Connection connection) {
      return connection;
    }
  }
}
