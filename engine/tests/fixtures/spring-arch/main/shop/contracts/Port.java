package shop.contracts;

import java.sql.Connection;
import java.util.function.Supplier;

public interface Port extends Supplier<Connection> {
  Connection open();

  Connection wait(String reason);

  Connection toString(int radix);

  @Override
  Connection get();

  static Port of(Connection connection) {
    return null;
  }

  default Connection fallback() {
    return null;
  }
}
