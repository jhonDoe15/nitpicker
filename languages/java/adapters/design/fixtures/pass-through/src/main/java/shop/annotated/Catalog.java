package shop.annotated;

import java.util.HashMap;
import java.util.Map;

class Catalog {
  private final Map<String, String> names = new HashMap<>();

  String find(String sku) {
    return names.getOrDefault(sku, "unknown");
  }

  void rename(String sku, String name) {
    if (name.isEmpty()) {
      throw new IllegalArgumentException("a name is needed");
    }
    names.put(sku, name);
  }

  void remove(String sku) {
    if (names.remove(sku) == null) {
      throw new IllegalStateException("no " + sku);
    }
  }
}
