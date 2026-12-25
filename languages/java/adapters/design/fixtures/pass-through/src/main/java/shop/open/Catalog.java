package shop.open;

import java.util.HashMap;
import java.util.Map;

public class Catalog {
  private final Map<String, String> names = new HashMap<>();

  public String find(String sku) {
    return names.getOrDefault(sku, "unknown");
  }

  public void rename(String sku, String name) {
    if (name.isEmpty()) {
      throw new IllegalArgumentException("a name is needed");
    }
    names.put(sku, name);
  }

  public void remove(String sku) {
    if (names.remove(sku) == null) {
      throw new IllegalStateException("no " + sku);
    }
  }
}
