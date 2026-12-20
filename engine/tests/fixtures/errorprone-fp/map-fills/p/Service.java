package p;

import java.util.EnumMap;
import java.util.HashMap;
import java.util.Map;

class Service {
  enum Kind { A, B }

  private final Map<Kind, Map<String, String>> filled = new EnumMap<>(Kind.class);
  private final Map<Kind, Map<String, String>> partial = new EnumMap<>(Kind.class);
  private final Map<Kind, Map<String, String>> removed = new EnumMap<>(Kind.class);
  private final Map<Kind, Map<String, String>> external = new EnumMap<>(Kind.class);
  private final Map<Kind, Map<String, String>> escaping = new EnumMap<>(Kind.class);

  Service() {
    for (Kind k : Kind.values()) filled.put(k, new HashMap<>());
    for (Kind k : Kind.values()) removed.put(k, new HashMap<>());
    for (Kind k : Kind.values()) escaping.put(k, new HashMap<>());
    for (Kind k : Kind.values()) {
      if (k != Kind.A) {
        partial.put(k, new HashMap<>());
      }
    }
    external.put(Kind.A, new HashMap<>());
  }

  void use(Kind k) {
    filled.get(k).put("a", "b");
    partial.get(k).put("a", "b");
    removed.get(k).put("a", "b");
    external.get(k).put("a", "b");
    escaping.get(k).put("a", "b");
  }

  void drop(Kind k) {
    removed.remove(k);
  }

  Map<Kind, Map<String, String>> leak() {
    return escaping;
  }
}

class Split {
  enum Kind { A, B }

  private final Map<Kind, Map<String, String>> byKind = new EnumMap<>(Kind.class);

  Split() {
    for (Kind k : Kind.values()) byKind.put(k, new HashMap<>());
  }

  Split(int unused) {}

  void use(Kind k) {
    byKind.get(k).put("a", "b");
  }
}

class Poisoned {
  enum Kind { A, B }

  private final Map<Kind, Map<String, String>> byKind = new EnumMap<>(Kind.class);

  Poisoned() {
    for (Kind k : Kind.values()) byKind.put(k, new HashMap<>());
  }

  void clearOut(Kind k) {
    byKind.put(k, null);
  }

  void use(Kind k) {
    byKind.get(k).put("a", "b");
  }
}

class Hasty {
  enum Kind { A, B }

  private final Map<Kind, StringBuilder> early = new EnumMap<>(Kind.class);
  private final Map<Kind, String> text = new EnumMap<>(Kind.class);

  Hasty(boolean skip) {
    if (skip) {
      return;
    }
    for (Kind k : Kind.values()) early.put(k, new StringBuilder());
    for (Kind k : Kind.values()) text.put(k, java.util.Objects.toString(null, null));
  }

  int use(Kind k) {
    return early.get(k).length() + text.get(k).length();
  }
}

class Handed {
  enum Kind { A, B }

  @lombok.Getter
  private final Map<Kind, Map<String, String>> byKind = new EnumMap<>(Kind.class);

  Handed() {
    for (Kind k : Kind.values()) byKind.put(k, new HashMap<>());
  }

  void use(Kind k) {
    byKind.get(k).put("a", "b");
  }
}
