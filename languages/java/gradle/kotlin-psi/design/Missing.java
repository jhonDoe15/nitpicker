package nitpicker.kotlinpsi.design;

import static nitpicker.kotlinpsi.syntax.Psi.m;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Set;
import nitpicker.kotlinpsi.syntax.Nullable;

record Missing(Set<String> ids) {
  List<Object> without(List<Map<String, Object>> facts) {
    List<Object> kept = new ArrayList<>();
    for (Map<String, Object> entry : facts) {
      Map<String, Object> left = new LinkedHashMap<>();
      entry.forEach((key, value) -> left.put(key, left(key, value)));
      kept.add(left);
    }
    return kept;
  }

  private @Nullable Object left(String key, @Nullable Object value) {
    if (value instanceof List<?> list) {
      return switch (key) {
        case "references", "calls" -> nonEmpty(present(list));
        case "paramUses" -> list.stream().map(this::use).toList();
        default -> list;
      };
    }
    return "forward".equals(key) && gone(value) ? null : value;
  }

  private Object use(Object use) {
    Map<?, ?> facts = (Map<?, ?>) use;
    List<?> forwards = (List<?>) Objects.requireNonNull(facts.get("forwards"));
    List<?> left = present(forwards);
    if (left.size() == forwards.size()) {
      return use;
    }
    return m(
        "param",
        facts.get("param"),
        "fields",
        facts.get("fields"),
        "forwards",
        left,
        "opaque",
        true);
  }

  private List<?> present(List<?> facts) {
    return facts.stream().filter(fact -> !gone(fact)).toList();
  }

  private boolean gone(@Nullable Object fact) {
    Object target = fact instanceof Map<?, ?> call ? call.get("target") : fact;
    return target != null && ids.contains(target);
  }

  static <T> @Nullable List<T> nonEmpty(List<T> list) {
    return list.isEmpty() ? null : list;
  }
}
