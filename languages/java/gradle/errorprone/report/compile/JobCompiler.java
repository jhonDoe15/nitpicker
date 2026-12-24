package nitpicker.errorprone.compile;

import java.io.IOException;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import nitpicker.errorprone.arguments.Options;
import nitpicker.errorprone.flags.CrashSite;
import nitpicker.errorprone.flags.PluginFlags;
import nitpicker.errorprone.jobs.Job;

public final class JobCompiler {
  private JobCompiler() {}

  public static Outcome outcome(Job job) throws IOException {
    Outcome narrowed = compiled(job);
    if (narrowed.errors().isEmpty() || job.whole().isEmpty()) {
      return narrowed;
    }
    List<Outcome> parts = new ArrayList<>();
    for (Job part : job.whole()) {
      parts.add(compiled(part));
    }
    return Outcome.joined(parts);
  }

  private static Outcome compiled(Job job) throws IOException {
    Outcome outcome = withoutCrashes(job.options(), job.sources()).outcomeOf(job.argumentsFile());
    return outcome.errors().isEmpty() && !outcome.crashes().isEmpty()
        ? withCrashedChecksElsewhere(job, outcome)
        : outcome;
  }

  private static Compilation withoutCrashes(List<String> options, List<String> sources)
      throws IOException {
    Map<CrashSite, String> crashes = new LinkedHashMap<>();
    while (true) {
      String plugin = PluginFlags.withoutCrashed(options.getLast(), crashes.keySet());
      Compilation compilation = Compilation.of(withPlugin(options, plugin), sources);
      int before = crashes.size();
      compilation.outcome().crashes().forEach(crashes::putIfAbsent);
      if (crashes.size() == before) {
        return compilation.withCrashes(crashes);
      }
    }
  }

  private static Outcome withCrashedChecksElsewhere(Job job, Outcome outcome) throws IOException {
    Map<CrashSite, String> crashes = new LinkedHashMap<>(outcome.crashes());
    while (true) {
      String plugin = PluginFlags.onlyCrashed(job.options().getLast(), crashes.keySet());
      Outcome elsewhere =
          withoutCrashes(withPlugin(job.options(), plugin), job.sources()).outcome();
      int before = crashes.size();
      elsewhere.crashes().forEach(crashes::putIfAbsent);
      if (crashes.size() == before) {
        List<String> entries = ofCrashedChecks(elsewhere.entries(), crashes.keySet());
        return new Outcome(Options.joined(outcome.entries(), entries), List.of(), crashes);
      }
    }
  }

  private static List<String> ofCrashedChecks(List<String> entries, Set<CrashSite> crashes) {
    List<String> messages =
        crashes.stream().map(site -> "\"message\":\"[" + site.check() + "]").distinct().toList();
    return entries.stream().filter(entry -> messages.stream().anyMatch(entry::contains)).toList();
  }

  private static List<String> withPlugin(List<String> options, String plugin) {
    List<String> changed = new ArrayList<>(options);
    changed.set(changed.size() - 1, plugin);
    return changed;
  }
}
