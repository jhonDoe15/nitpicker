package shop.contracts;

import java.sql.Connection;
import kotlin.Metadata;

@Metadata
public class KotlinDefaults {
  private Connection held;

  public Connection getHeld() {
    return null;
  }

  public Connection getLoose() {
    return null;
  }
}
