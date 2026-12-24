package nitpicker.errorprone;

import java.io.IOException;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Optional;
import nitpicker.errorprone.arguments.ArgumentsFile;
import nitpicker.errorprone.compile.Outcome;
import nitpicker.errorprone.flags.Checks;
import nitpicker.errorprone.jobs.FixChecks;
import nitpicker.errorprone.jobs.Job;
import nitpicker.errorprone.jobs.JobPlanner;

public final class ErrorProneReport {
  private static final int FIRST_ARGUMENTS_FILE = 2;

  private ErrorProneReport() {}

  public static void main(String[] args) throws IOException {
    Settings settings =
        new Settings(
            Integer.getInteger("nitpicker.errorprone.workers", 1),
            Long.getLong("nitpicker.errorprone.deadline", Long.MAX_VALUE),
            System.getProperty("nitpicker.errorprone.toolPath", ""));
    System.exit(run(args, settings, System.err));
  }

  static int run(String[] args, Settings settings, PrintStream log) throws IOException {
    long started = System.currentTimeMillis();
    Path report = Path.of(args[0]);
    Checks checks = Checks.read(Path.of(args[1]));
    try (FixChecks fixChecks = new FixChecks()) {
      JobPlanner planner = new JobPlanner(checks, fixChecks, settings.workers());
      List<Job> jobs = new ArrayList<>();
      for (String file : Arrays.asList(args).subList(FIRST_ARGUMENTS_FILE, args.length)) {
        jobs.addAll(planner.jobs(ArgumentsFile.read(Path.of(file), settings.toolPath())));
      }
      Optional<Outcome> outcome = new JobRunner(settings).outcome(jobs);
      if (outcome.isPresent()) {
        return written(report, outcome.get(), log);
      }
      write(report.resolveSibling(Settings.SKIPPED), Settings.skipReason(started));
      write(report, "[]\n");
      return 0;
    }
  }

  private static int written(Path report, Outcome outcome, PrintStream log) throws IOException {
    if (!outcome.errors().isEmpty()) {
      log.println(String.join("\n", outcome.errors()));
      return 1;
    }
    List<String> entries = new ArrayList<>(outcome.entries());
    entries.addAll(outcome.crashes().values());
    write(report, "[" + String.join(",\n", entries) + "]\n");
    return 0;
  }

  private static void write(Path file, String text) throws IOException {
    Files.writeString(file, text, StandardCharsets.UTF_8);
  }
}
