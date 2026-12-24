package nitpicker.kotlinpsi.design.collect;

import static nitpicker.kotlinpsi.syntax.Psi.m;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import nitpicker.kotlinpsi.design.model.Kinds;
import nitpicker.kotlinpsi.design.model.Owner;
import nitpicker.kotlinpsi.syntax.Nullable;

public final class Reads {
  private record Read(Owner type, int line, Set<String> fields, Set<String> decided) {
    private Map<String, Object> facts() {
      return m(
          "type",
          type.id(),
          "fields",
          new ArrayList<>(fields),
          "decided",
          decided.isEmpty() ? null : new ArrayList<>(decided),
          "line",
          line);
    }
  }

  public record Access(String field, boolean decided, int line) {}

  private final Map<Object, Read> byValue = new LinkedHashMap<>();

  public void record(Object value, @Nullable Owner type, Access access) {
    if (type == null || !type.listed() || !Kinds.valueLike(type)) {
      return;
    }
    Read read =
        byValue.computeIfAbsent(
            value,
            key -> new Read(type, access.line(), new LinkedHashSet<>(), new LinkedHashSet<>()));
    read.fields().add(access.field());
    if (access.decided()) {
      read.decided().add(access.field());
    }
  }

  public List<Object> facts() {
    List<Object> facts = new ArrayList<>();
    for (Read read : byValue.values()) {
      facts.add(read.facts());
    }
    return facts;
  }
}
