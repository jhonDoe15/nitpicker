package nitpicker.kotlinpsi.facts.source;

import java.util.ArrayList;
import java.util.EnumMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import nitpicker.kotlinpsi.json.Json;

public final class Collected {
  private final Map<Kind, List<Object>> facts = new EnumMap<>(Kind.class);
  private final Set<Object> calls = new LinkedHashSet<>();
  private final Set<Object> references = new LinkedHashSet<>();

  public enum Kind {
    CLASSES,
    FUNCTIONS,
    PROPERTIES,
    GLOBALS,
    WAITS,
    TIMEOUTS,
    PREDICATES,
    UPDATES,
    HANDLERS,
    LOOKUPS,
    TYPED,
    TYPE_ALIASES
  }

  public List<Object> of(Kind kind) {
    return facts.computeIfAbsent(kind, unused -> new ArrayList<>());
  }

  public void add(Kind kind, Map<String, Object> fact) {
    of(kind).add(fact);
  }

  public void addCall(Map<String, Object> call) {
    calls.add(new Json.Raw(Json.of(call)));
  }

  public void addReference(String name) {
    references.add(name);
  }

  public List<Object> calls() {
    return new ArrayList<>(calls);
  }

  public List<Object> references() {
    return new ArrayList<>(references);
  }
}
