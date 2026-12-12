package shop.contracts;

import java.sql.Connection;
import kotlin.Metadata;

@Metadata(d2 = {"connection"})
public class KotlinData {
  public Connection component1() {
    return null;
  }

  public Connection component12() {
    return null;
  }

  public KotlinData copy(Connection connection) {
    return this;
  }

  public static KotlinData copy$default(KotlinData data, Connection connection, int mask, Object marker) {
    return data;
  }
}
