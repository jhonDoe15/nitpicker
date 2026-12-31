import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.TreeMap;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.stream.Collectors;
import net.sourceforge.pmd.lang.rule.Rule;
import net.sourceforge.pmd.lang.rule.RuleSetLoader;
import net.sourceforge.pmd.properties.PropertyDescriptor;

public final class PmdProperties {
  private static final List<String> CATEGORIES =
      List.of(
          "bestpractices", "codestyle", "design", "documentation", "errorprone", "multithreading",
          "performance", "security");
  private static final String ON_EVERY_RULE = "violationSuppress";
  private static final String COMPILED_LATER = "xpath";
  private static final Pattern QUOTED = Pattern.compile("'([^']+)'");

  private PmdProperties() {}

  public static void main(String[] args) {
    Map<String, String> rules = new TreeMap<>();
    RuleSetLoader loader = new RuleSetLoader();
    for (String category : CATEGORIES) {
      for (Rule rule : loader.loadFromResource("category/java/" + category + ".xml").getRules()) {
        rules.put(
            rule.getName(),
            "{\"category\": \"" + category + "\", \"properties\": " + properties(rule) + "}");
      }
    }
    System.out.println(object(rules));
  }

  private static String properties(Rule rule) {
    Map<String, String> kinds = new TreeMap<>();
    for (PropertyDescriptor<?> property : rule.getPropertyDescriptors()) {
      if (!property.name().startsWith(ON_EVERY_RULE)
          && !property.name().equals(COMPILED_LATER)) {
        kind(property, rule).ifPresent(kind -> kinds.put(property.name(), "\"" + kind + "\""));
      }
    }
    return object(kinds);
  }

  private static String object(Map<String, String> members) {
    return members.entrySet().stream()
        .map(member -> "\"" + member.getKey() + "\": " + member.getValue())
        .collect(Collectors.joining(", ", "{", "}"));
  }

  private static <T> Optional<String> kind(PropertyDescriptor<T> property, Rule rule) {
    if (accepts(property, "[") && accepts(property, "a,b") && accepts(property, "1")) {
      return Optional.of("any");
    }
    if (accepts(property, "[a]") && accepts(property, "a+") && !accepts(property, "[")) {
      return Optional.of("pattern");
    }
    if (rule.getProperty(property) instanceof Integer number) {
      return Optional.of(
          edge(property, number, 0) + ".." + edge(property, number, Integer.MAX_VALUE));
    }
    String choices =
        QUOTED
            .matcher(refusal(property, "no such choice"))
            .results()
            .map(found -> found.group(1))
            .filter(choice -> accepts(property, choice))
            .distinct()
            .sorted()
            .collect(Collectors.joining("|"));
    return choices.isEmpty() ? Optional.empty() : Optional.of(choices);
  }

  private static int edge(PropertyDescriptor<?> property, int accepted, int limit) {
    if (accepts(property, String.valueOf(limit))) {
      return limit;
    }
    long inside = accepted;
    long outside = limit;
    while (Math.abs(outside - inside) > 1) {
      long middle = (inside + outside) / 2;
      if (accepts(property, String.valueOf(middle))) {
        inside = middle;
      } else {
        outside = middle;
      }
    }
    return (int) inside;
  }

  private static boolean accepts(PropertyDescriptor<?> property, String value) {
    return refusal(property, value).isEmpty();
  }

  private static String refusal(PropertyDescriptor<?> property, String value) {
    try {
      property.serializer().fromString(value);
      return "";
    } catch (IllegalArgumentException refused) {
      return String.valueOf(refused.getMessage()) + " ";
    }
  }
}
