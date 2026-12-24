package nitpicker.errorprone.compile;

import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import nitpicker.errorprone.flags.CrashSite;

public record Outcome(List<String> entries, List<String> errors, Map<CrashSite, String> crashes) {
  public static Outcome joined(List<Outcome> outcomes) {
    Map<CrashSite, String> crashes = new LinkedHashMap<>();
    for (Outcome outcome : outcomes) {
      outcome.crashes().forEach(crashes::putIfAbsent);
    }
    return new Outcome(
        outcomes.stream().flatMap(outcome -> outcome.entries().stream()).toList(),
        outcomes.stream().flatMap(outcome -> outcome.errors().stream()).toList(),
        crashes);
  }
}
