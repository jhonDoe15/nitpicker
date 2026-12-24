package nitpicker.structure;

import com.sun.source.tree.CompilationUnitTree;
import com.sun.source.util.JavacTask;
import com.sun.source.util.SourcePositions;
import com.sun.source.util.Trees;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Optional;
import javax.tools.Diagnostic;
import javax.tools.DiagnosticCollector;
import javax.tools.JavaCompiler;
import javax.tools.JavaFileObject;
import javax.tools.StandardJavaFileManager;
import javax.tools.ToolProvider;

public final class StructureReport {
  private final Path projectDir;
  private final List<String> units = new ArrayList<>();
  private final List<String> files = new ArrayList<>();
  private final List<String> classes = new ArrayList<>();
  private final List<String> errors = new ArrayList<>();

  public StructureReport(Path projectDir) {
    this.projectDir = projectDir;
  }

  public List<String> errors() {
    return List.copyOf(errors);
  }

  public void read(List<Path> sources) throws IOException {
    JavaCompiler compiler =
        Optional.ofNullable(ToolProvider.getSystemJavaCompiler())
            .orElseThrow(
                () ->
                    new IllegalStateException(
                        "Running on a JRE without jdk.compiler; a JDK is required"));
    DiagnosticCollector<JavaFileObject> diagnostics = new DiagnosticCollector<>();
    try (StandardJavaFileManager manager =
        compiler.getStandardFileManager(null, null, StandardCharsets.UTF_8)) {
      for (Path source : sources) {
        Iterable<? extends JavaFileObject> parsed = manager.getJavaFileObjects(source);
        List<String> options = List.of("-proc:none");
        measure(
            source,
            (JavacTask) compiler.getTask(null, manager, diagnostics, options, null, parsed));
      }
    }
    errors.addAll(
        diagnostics.getDiagnostics().stream()
            .filter(diagnostic -> Diagnostic.Kind.ERROR.equals(diagnostic.getKind()))
            .map(this::describe)
            .toList());
  }

  public void write(Path unitsOutput, Path classesOutput) throws IOException {
    Files.writeString(unitsOutput, "[" + String.join(",", units) + "]\n", StandardCharsets.UTF_8);
    String packages = "{\"files\":{" + String.join(",", files) + "},";
    String types = "\"classes\":[" + String.join(",", classes) + "]}\n";
    Files.writeString(classesOutput, packages + types, StandardCharsets.UTF_8);
  }

  private void measure(Path source, JavacTask task) throws IOException {
    SourcePositions positions = Trees.instance(task).getSourcePositions();
    for (CompilationUnitTree unit : task.parse()) {
      SourceFile file = new SourceFile(relative(source), unit, positions);
      new UnitCollector(file, units).scan(unit, "");
      files.add(file.json());
      new ClassCollector(file, classes).scan(unit, "");
    }
  }

  private String relative(Path file) {
    return projectDir.relativize(file.toAbsolutePath().normalize()).toString().replace('\\', '/');
  }

  private String describe(Diagnostic<? extends JavaFileObject> diagnostic) {
    String where =
        Optional.ofNullable(diagnostic.getSource())
            .map(source -> relative(Path.of(source.toUri())))
            .orElse("");
    return where + ":" + diagnostic.getLineNumber() + ": " + diagnostic.getMessage(Locale.ROOT);
  }
}
