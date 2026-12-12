package shop.contracts;

import java.sql.Connection;
import kotlin.Metadata;

@Metadata(d2 = {})
public class EmptyNames {
  private Connection held;

  public Connection getHeld() {
    return null;
  }

  public static class $Odd {
    public Connection connection() {
      return null;
    }
  }

  public static class Two$$Dollars {
    public Connection connection() {
      return null;
    }
  }
}
