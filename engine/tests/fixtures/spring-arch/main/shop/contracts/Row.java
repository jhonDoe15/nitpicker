package shop.contracts;

import java.sql.Connection;
import java.sql.ResultSet;

public record Row(ResultSet rows, int size) {
  public Connection other() {
    return null;
  }

  public ResultSet rows(int at) {
    return null;
  }
}
