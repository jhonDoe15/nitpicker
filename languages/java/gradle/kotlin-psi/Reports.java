package nitpicker.kotlinpsi;

import static nitpicker.kotlinpsi.syntax.Psi.m;

import java.io.IOException;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.List;
import java.util.Set;
import java.util.function.Supplier;
import java.util.regex.PatternSyntaxException;
import nitpicker.kotlinpsi.bodies.Throwing;
import nitpicker.kotlinpsi.design.model.Source;
import nitpicker.kotlinpsi.facts.FactsCollector;
import nitpicker.kotlinpsi.input.Options;
import nitpicker.kotlinpsi.input.ParsedSource;
import nitpicker.kotlinpsi.json.Json;
import nitpicker.kotlinpsi.metrics.DetektCounts;
import nitpicker.kotlinpsi.metrics.FileClasses;
import nitpicker.kotlinpsi.metrics.MetricsCollector;
import nitpicker.kotlinpsi.metrics.Types;
import nitpicker.kotlinpsi.mutation.MutationFacts;

/**
 * The metrics report (functions, class names and types, see {@link MetricsCollector} and {@link
 * Types}), the design facts and the mutation facts cover the main sources only; the detekt counts
 * ({@link DetektCounts}) and the review facts ({@link FactsCollector}) cover the test sources too.
 */
final class Reports {
  private static final String MUTATION_REPORT = "kotlin-mutation-facts.json";

  private final PrintStream problems;
  private final List<ParsedSource> sources;
  private final List<ParsedSource> mainSources;
  private final Design design;

  @FunctionalInterface
  interface Design {
    Object of(List<Source> sources);
  }

  Reports(PrintStream problems, List<ParsedSource> sources, Design design) {
    this.problems = problems;
    this.sources = sources;
    this.design = design;
    this.mainSources = sources.stream().filter(source -> !source.test()).toList();
  }

  void write(Options options) throws IOException {
    String metrics = Json.of(metrics());
    String facts = Json.of(m("files", facts(), "design", designOf()));
    String mutation = Json.of(m("files", mutation()));
    Files.writeString(
        options.factsOutput().resolveSibling(MUTATION_REPORT),
        mutation + "\n",
        StandardCharsets.UTF_8);
    Files.writeString(options.metricsOutput(), metrics + "\n", StandardCharsets.UTF_8);
    Files.writeString(options.factsOutput(), facts + "\n", StandardCharsets.UTF_8);
  }

  private Object metrics() {
    List<Object> functions = new ArrayList<>();
    List<Object> classes = new ArrayList<>();
    List<Object> types = new ArrayList<>();
    FileClasses fileClasses = new FileClasses();
    for (ParsedSource source : mainSources) {
      measure(
          source.relative() + ": too deeply nested to measure the functions; the file is skipped",
          functions,
          () -> MetricsCollector.of(source));
      classes.add(fileClasses.describe(source));
      types.addAll(Types.of(source));
    }
    return m(
        "functions", functions, "files", classes, "types", types, "detektCounts", detektCounts());
  }

  private List<Object> detektCounts() {
    List<Object> counts = new ArrayList<>();
    for (ParsedSource source : sources) {
      measure(
          source.relative() + ": too deeply nested to count the detekt rules; the file is skipped",
          counts,
          () -> DetektCounts.of(source));
    }
    return counts;
  }

  private void measure(String tooDeep, List<Object> all, Supplier<List<Object>> measured) {
    try {
      all.addAll(measured.get());
    } catch (StackOverflowError overflow) {
      problems.println(tooDeep);
    }
  }

  private List<Object> facts() {
    Set<String> nothing =
        Throwing.nothingFunctions(mainSources.stream().map(ParsedSource::file).toList());
    List<Object> facts = new ArrayList<>();
    for (ParsedSource source : sources) {
      facts.add(factsOf(source, nothing));
    }
    return facts;
  }

  private Object factsOf(ParsedSource source, Set<String> nothing) {
    try {
      FactsCollector collector = new FactsCollector(source, nothing);
      collector.collect();
      return collector.result();
    } catch (StackOverflowError | PatternSyntaxException tooDeep) {
      return skipped(source);
    }
  }

  private Object skipped(ParsedSource source) {
    problems.println(
        source.relative() + ": too deeply nested to collect review facts; the file is skipped");
    return m("file", source.relative(), "test", source.test(), "skipped", true);
  }

  private Object designOf() {
    try {
      List<Source> production = new ArrayList<>();
      for (ParsedSource source : mainSources) {
        production.add(new Source(source.file(), source.relative(), source.text()));
      }
      return design.of(production);
    } catch (RuntimeException | StackOverflowError failed) {
      problems.println("design facts failed: " + failed);
      return m("error", String.valueOf(failed));
    }
  }

  private List<Object> mutation() {
    MutationFacts mutation =
        new MutationFacts(mainSources.stream().map(ParsedSource::file).toList());
    List<Object> entries = new ArrayList<>();
    for (ParsedSource source : mainSources) {
      try {
        entries.add(mutation.describe(source.file(), source.text(), source.relative()));
      } catch (StackOverflowError | RuntimeException failed) {
        problems.println(
            source.relative()
                + ": mutation facts could not be collected ("
                + failed
                + "); the file is skipped");
      }
    }
    return entries;
  }
}
