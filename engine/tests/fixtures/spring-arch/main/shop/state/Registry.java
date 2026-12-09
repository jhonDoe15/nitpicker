package shop.state;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

public final class Registry {
  public static final Registry INSTANCE = new Registry();
  private final Map<String, String> names = new HashMap<>();

  void put(String name) {
    names.put(name, name);
  }
}

enum Mode {
  ON;

  final List<String> seen = new ArrayList<>();
}
