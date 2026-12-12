package shop.contracts;

import java.sql.Connection;

public class Child extends Parent {
  @Override
  public Connection shared() {
    return null;
  }
}
