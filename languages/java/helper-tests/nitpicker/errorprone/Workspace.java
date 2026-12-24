package nitpicker.errorprone;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.IOException;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Objects;
import java.util.regex.Pattern;
import java.util.stream.Collectors;
import java.util.stream.Stream;

record Workspace(Path root, Settings settings) {
  record Run(int status, String report, String log) {
    private static final Pattern FINDING =
        Pattern.compile(
            "\"file\":\"[^\"]*/([^/\"]+)\",\"line\":(\\d+).*\"message\":\"\\[(\\w+)\\]");

    List<String> findings() {
      return FINDING
          .matcher(report)
          .results()
          .map(found -> found.group(3) + " " + found.group(1) + ":" + found.group(2))
          .sorted()
          .toList();
    }

    List<String> findings(String check) {
      return findings().stream().filter(finding -> finding.startsWith(check + " ")).toList();
    }
  }

  static final String CHECKS = "gradle/errorprone/checks.json";
  static final String LOMBOK = System.getProperty("helper.lombok");
  private static final List<String> COMPILER_OPTIONS =
      List.of(
          "-XDcompilePolicy=simple",
          "-XDaddTypeAnnotationsToSymbol=true",
          "--should-stop=ifError=FLOW",
          "-Xmaxwarns",
          "1000",
          "-encoding",
          "UTF-8");

  static Workspace in(Path root) {
    return in(root, 1);
  }

  static Workspace in(Path root, int workers) {
    String tools =
        Stream.of(System.getProperty("java.class.path").split(File.pathSeparator, -1))
            .filter(entry -> entry.endsWith(".jar"))
            .collect(Collectors.joining(File.pathSeparator));
    return new Workspace(root, new Settings(workers, Long.MAX_VALUE, tools));
  }

  Workspace withDeadline(long deadline) {
    return new Workspace(root, new Settings(settings.workers(), deadline, settings.toolPath()));
  }

  void write(String name, String text) throws IOException {
    Files.writeString(Path.of(source(name, "")), text, StandardCharsets.UTF_8);
  }

  String source(String name, String text) throws IOException {
    Path file = root.resolve("src").resolve(name);
    Files.createDirectories(file.getParent());
    return Files.writeString(file, text, StandardCharsets.UTF_8).toString();
  }

  String arguments(List<String> lines, String... sources) throws IOException {
    int number = Objects.requireNonNull(root.toFile().list()).length;
    Path classes = Files.createDirectories(root.resolve("classes" + number));
    Path generated = Files.createDirectories(root.resolve("generated" + number));
    List<String> head = List.of("-d", classes.toString(), "-s", generated.toString());
    List<String> text =
        Stream.of(head, COMPILER_OPTIONS, lines, List.of("--sources"), List.of(sources))
            .flatMap(List::stream)
            .toList();
    return Files.write(root.resolve("arguments" + number), text).toString();
  }

  Run run(String... argumentsFiles) throws IOException {
    Path report = root.resolve("report.json");
    List<String> args = new ArrayList<>(List.of(report.toString(), CHECKS));
    args.addAll(List.of(argumentsFiles));
    ByteArrayOutputStream log = new ByteArrayOutputStream();
    int status =
        ErrorProneReport.run(
            args.toArray(String[]::new),
            settings,
            new PrintStream(log, true, StandardCharsets.UTF_8));
    String text = Files.exists(report) ? Files.readString(report) : "";
    return new Run(status, text, log.toString(StandardCharsets.UTF_8));
  }

  List<String> files(String folder) throws IOException {
    try (Stream<Path> files = Files.walk(root.resolve(folder))) {
      return files.filter(Files::isRegularFile).map(Path::toString).sorted().toList();
    }
  }
}
