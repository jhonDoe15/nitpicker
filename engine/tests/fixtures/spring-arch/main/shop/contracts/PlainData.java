package shop.contracts;

import java.sql.Connection;

public class PlainData {
  private Connection name;

  public Connection component1() {
    return null;
  }

  public Connection getName() {
    return null;
  }

  public PlainData copy(Connection connection) {
    return this;
  }

  public static PlainData copy$default(PlainData data, Connection connection, int mask, Object marker) {
    return data;
  }
}
