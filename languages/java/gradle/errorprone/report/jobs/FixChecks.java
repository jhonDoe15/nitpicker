package nitpicker.errorprone.jobs;

import java.io.File;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.FileVisitOption;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Optional;
import java.util.stream.Stream;
import javax.tools.DiagnosticCollector;
import javax.tools.JavaCompiler;
import javax.tools.JavaFileObject;
import javax.tools.StandardJavaFileManager;
import javax.tools.ToolProvider;
import nitpicker.errorprone.arguments.ArgumentsFile;
import nitpicker.errorprone.arguments.Options;

public final class FixChecks implements AutoCloseable {
  private static final List<String> COMPILER_PACKAGES =
      List.of(
          "api", "file", "main", "model", "parser", "processing", "tree", "util", "code", "comp");
  private static final String SERVICES = "META-INF";

  private final Map<List<String>, Path> built = new HashMap<>();

  List<String> addedTo(List<String> options, ArgumentsFile arguments) throws IOException {
    Optional<Path> sources = arguments.fixChecks();
    Optional<String> processors = Options.value(options, Options.PROCESSOR_PATH);
    if (sources.isEmpty() || processors.isEmpty()) {
      return options;
    }
    Path classes = classes(sources.get(), processors.get());
    return Options.replaced(
        options, Options.PROCESSOR_PATH, path -> path + File.pathSeparator + classes);
  }

  private Path classes(Path sources, String classpath) throws IOException {
    List<String> key = List.of(sources.toString(), classpath);
    Path known = built.get(key);
    if (known != null) {
      return known;
    }
    Path output = Files.createTempDirectory("nitpicker-fix-checks");
    built.put(key, output);
    compile(sources, output, classpath);
    copyServices(sources, output);
    return output;
  }

  private static void compile(Path sources, Path output, String classpath) throws IOException {
    List<String> options =
        new ArrayList<>(
            List.of("-proc:none", "-d", output.toString(), Options.CLASSPATH, classpath));
    for (String name : COMPILER_PACKAGES) {
      options.add("--add-exports=jdk.compiler/com.sun.tools.javac." + name + "=ALL-UNNAMED");
    }
    JavaCompiler compiler = ToolProvider.getSystemJavaCompiler();
    DiagnosticCollector<JavaFileObject> diagnostics = new DiagnosticCollector<>();
    try (StandardJavaFileManager manager =
        compiler.getStandardFileManager(diagnostics, Locale.ROOT, StandardCharsets.UTF_8)) {
      var files = manager.getJavaFileObjectsFromPaths(javaFiles(sources));
      if (!compiler.getTask(null, manager, diagnostics, options, null, files).call()) {
        throw new IOException("The fix checks do not compile: " + diagnostics.getDiagnostics());
      }
    }
  }

  private static List<Path> javaFiles(Path sources) throws IOException {
    try (Stream<Path> files = Files.walk(sources)) {
      return files.filter(file -> file.toString().endsWith(".java")).sorted().toList();
    }
  }

  private static void copyServices(Path sources, Path output) throws IOException {
    try (Stream<Path> found =
        Files.find(
            sources.resolve(SERVICES),
            Integer.MAX_VALUE,
            (file, attributes) -> attributes.isRegularFile(),
            FileVisitOption.FOLLOW_LINKS)) {
      for (Path file : found.toList()) {
        Path target = output.resolve(sources.relativize(file).toString());
        Files.createDirectories(target.resolveSibling(""));
        Files.copy(file, target);
      }
    }
  }

  @Override
  public void close() throws IOException {
    for (Path folder : built.values()) {
      try (Stream<Path> files = Files.walk(folder)) {
        files.sorted(Comparator.reverseOrder()).map(Path::toFile).forEach(File::delete);
      }
    }
  }
}
