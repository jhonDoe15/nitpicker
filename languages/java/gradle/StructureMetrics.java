import java.io.IOException;
import java.io.PrintStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.stream.Stream;
import nitpicker.structure.StructureReport;

public final class StructureMetrics {
  private static final int MAX_REPORTED_ERRORS = 5;
  private static final int FIRST_ROOT = 3;

  private StructureMetrics() {}

  public static void main(String[] args) throws IOException {
    System.exit(run(System.err, args));
  }

  static int run(PrintStream log, String... args) throws IOException {
    Path projectDir = Path.of(args[2]).toAbsolutePath().normalize();
    List<Path> sources = new ArrayList<>();
    for (int index = FIRST_ROOT; index < args.length; index++) {
      sources.addAll(sourceFiles(projectDir.resolve(args[index])));
    }
    StructureReport report = new StructureReport(projectDir);
    report.read(sources);
    List<String> errors = report.errors();
    if (!errors.isEmpty()) {
      log.println("StructureMetrics could not parse the sources:");
      errors.stream().limit(MAX_REPORTED_ERRORS).forEach(log::println);
      return 1;
    }
    report.write(Path.of(args[0]), Path.of(args[1]));
    return 0;
  }

  private static List<Path> sourceFiles(Path root) throws IOException {
    if (!Files.exists(root)) {
      return List.of();
    }
    try (Stream<Path> walk = Files.walk(root)) {
      return walk.filter(file -> file.toString().endsWith(".java")).sorted().toList();
    }
  }
}
