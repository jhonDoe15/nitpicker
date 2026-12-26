package nitpicker.designfacts;

import com.sun.source.tree.CompilationUnitTree;
import com.sun.source.util.JavacTask;
import com.sun.source.util.SourcePositions;
import com.sun.source.util.Trees;
import java.io.IOException;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Set;
import javax.tools.JavaCompiler;
import javax.tools.JavaFileObject;
import javax.tools.StandardJavaFileManager;
import javax.tools.ToolProvider;
import nitpicker.designfacts.facts.CallableFacts;
import nitpicker.designfacts.facts.Mutability;
import nitpicker.designfacts.facts.Prepare;
import nitpicker.designfacts.facts.Surface;
import nitpicker.designfacts.facts.TypeFacts;
import nitpicker.designfacts.model.MethodInfo;
import nitpicker.designfacts.model.TypeInfo;
import nitpicker.designfacts.model.Unit;
import nitpicker.designfacts.resolve.Lookup;
import nitpicker.designfacts.resolve.Project;
import nitpicker.designfacts.resolve.Typer;

public final class DesignFacts {
  private static final int MAX_REPORTED_ERRORS = 5;

  private DesignFacts() {}

  public static void main(String[] args) throws IOException {
    System.exit(run(System.err, args));
  }

  public static int run(PrintStream problems, String... args) throws IOException {
    Path output = Path.of(args[0]);
    Path root = Path.of(args[1]).toAbsolutePath().normalize();
    List<Path> files = sourceFiles(root, Path.of(args[2]));
    ParseErrors errors = new ParseErrors(root);
    List<Unit> units = files.isEmpty() ? List.of() : parse(root, files, errors);
    if (!errors.isEmpty()) {
      problems.println("DesignFacts could not parse the sources:");
      errors.first(MAX_REPORTED_ERRORS).forEach(problems::println);
      return 1;
    }
    String json = JsonOut.of(facts(root, units)) + "\n";
    Files.writeString(output, json, StandardCharsets.UTF_8);
    return 0;
  }

  private static List<Path> sourceFiles(Path root, Path list) throws IOException {
    List<Path> files = new ArrayList<>();
    for (String line : Files.readAllLines(list, StandardCharsets.UTF_8)) {
      if (!line.isBlank()) {
        files.add(root.resolve(line).normalize());
      }
    }
    return files;
  }

  private static List<Unit> parse(Path root, List<Path> files, ParseErrors errors)
      throws IOException {
    JavaCompiler compiler =
        Objects.requireNonNull(
            ToolProvider.getSystemJavaCompiler(),
            "Running on a JRE without jdk.compiler; a JDK is required");
    try (StandardJavaFileManager manager =
        compiler.getStandardFileManager(null, null, StandardCharsets.UTF_8)) {
      Iterable<? extends JavaFileObject> sources = manager.getJavaFileObjectsFromPaths(files);
      List<String> options = List.of("-proc:none");
      JavacTask task = (JavacTask) compiler.getTask(null, manager, errors, options, null, sources);
      SourcePositions positions = Trees.instance(task).getSourcePositions();
      List<Unit> units = new ArrayList<>();
      for (CompilationUnitTree tree : task.parse()) {
        String file = ParseErrors.relative(root, tree.getSourceFile());
        units.add(new Unit(file, tree, positions));
      }
      return units;
    }
  }

  private static Map<String, Object> facts(Path root, List<Unit> units) {
    Project project = new Project(units);
    Prepare.run(project, root);
    Lookup lookup = new Lookup(project);
    Typer typer = new Typer(project, lookup);
    Surface surface = new Surface(project, lookup);
    TypeFacts typeFacts = new TypeFacts(new Mutability(typer), project);
    CallableFacts callableFacts = new CallableFacts(typer, surface);
    Bundle bundle = new Bundle();
    for (TypeInfo type : project.types) {
      bundle.types.add(typeFacts.build(type));
      bundle.addCallables(type, callableFacts);
    }
    return bundle.toMap(units);
  }

  private static final class Bundle {
    private final List<Map<String, Object>> types = new ArrayList<>();
    private final List<Map<String, Object>> callables = new ArrayList<>();
    private final Set<String> starters = new HashSet<>();

    private void addCallables(TypeInfo type, CallableFacts callableFacts) {
      for (MethodInfo method : type.methods) {
        callables.add(callableFacts.build(method));
        if (method.tree != null && Surface.isMain(method)) {
          starters.add(type.unit.file);
        }
      }
    }

    private Map<String, Object> toMap(List<Unit> units) {
      List<Map<String, Object>> modules = new ArrayList<>();
      for (Unit unit : units) {
        Map<String, Object> module = new LinkedHashMap<>();
        module.put("file", unit.file);
        module.put("role", "production");
        module.put("entry", starters.contains(unit.file) ? Boolean.TRUE : null);
        modules.add(module);
      }
      Map<String, Object> result = new LinkedHashMap<>();
      result.put("modules", modules);
      result.put("types", types);
      result.put("callables", callables);
      return result;
    }
  }
}
