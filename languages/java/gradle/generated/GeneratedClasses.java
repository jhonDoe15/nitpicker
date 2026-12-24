import java.io.File;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.stream.Collectors;
import java.util.stream.Stream;

/**
 * Writes the class files of hand-written sources, one absolute path per line, for SpotBugs'
 * -analyzeFromFile. Arguments: the list file, then {@code --classes <dir>}, {@code --generated
 * <dir>} and {@code --written <dir>}, each repeated as needed. A class is generated when its source
 * declares it (or the type it is nested in, or the Kotlin file facade) in a generated root and no
 * source of a written root declares it.
 */
public final class GeneratedClasses {
  private static final Pattern CLASS = Pattern.compile("\\.class\\z");
  private static final Pattern SOURCE = Pattern.compile("\\.(?:java|kt)\\z");
  private static final Pattern PACKAGE =
      Pattern.compile("^\\s*package\\s+([\\w.]+)", Pattern.MULTILINE);
  private static final Pattern TYPE =
      Pattern.compile(
          "^(?:(?:public|private|protected|internal|abstract|final|sealed|non-sealed|open|data|enum|annotation|inner"
              + "|value|static|strictfp|fun)\\s+)*(?:class|interface|enum|record|object|@interface)\\s+"
              + "([\\p{L}_$][\\p{L}\\p{N}_$]*)",
          Pattern.MULTILINE);

  private GeneratedClasses() {}

  public static void main(String[] args) throws IOException {
    List<Path> classes = new ArrayList<>();
    List<Path> generated = new ArrayList<>();
    List<Path> written = new ArrayList<>();
    Map<String, List<Path>> flags =
        Map.of("--classes", classes, "--generated", generated, "--written", written);
    for (int index = 1; index + 1 < args.length; index += 2) {
      List<Path> named = flags.get(args[index]);
      if (named == null) {
        throw new IllegalArgumentException("Unknown argument " + args[index]);
      }
      named.add(Path.of(args[index + 1]));
    }
    List<String> kept = handWritten(classes, declaredTypes(generated), declaredTypes(written));
    Files.write(Path.of(args[0]), kept, StandardCharsets.UTF_8);
  }

  private static List<String> handWritten(
      List<Path> directories, Set<String> generated, Set<String> written) throws IOException {
    List<Path> kept = new ArrayList<>();
    for (Path directory : directories) {
      List<Path> found = files(directory, CLASS);
      found.removeIf(file -> isGenerated(generated, written, stem(directory, file)));
      kept.addAll(found);
    }
    return kept.stream()
        .map(file -> file.toAbsolutePath().toString())
        .collect(Collectors.toCollection(ArrayList::new));
  }

  private static List<Path> files(Path directory, Pattern name) throws IOException {
    if (!Files.isDirectory(directory)) {
      return new ArrayList<>();
    }
    try (Stream<Path> walk = Files.walk(directory)) {
      return walk.filter(file -> name.matcher(file.toString()).find())
          .sorted()
          .collect(Collectors.toCollection(ArrayList::new));
    }
  }

  private static String stem(Path directory, Path file) {
    String path = directory.relativize(file).toString().replace(File.separatorChar, '/');
    return path.substring(0, path.lastIndexOf('.'));
  }

  static boolean isGenerated(Set<String> generated, Set<String> written, String stem) {
    if (written.contains(stem)) {
      return false;
    }
    for (int cut = stem.length(); cut > 0; cut = stem.lastIndexOf('$', cut - 1)) {
      if (generated.contains(stem.substring(0, cut))) {
        return true;
      }
    }
    return false;
  }

  static Set<String> declaredTypes(List<Path> roots) throws IOException {
    Set<String> types = new HashSet<>();
    for (Path root : roots) {
      for (Path source : files(root, SOURCE)) {
        types.addAll(declaredTypes(source));
      }
    }
    return types;
  }

  private static List<String> declaredTypes(Path source) throws IOException {
    String text = new String(Files.readAllBytes(source), StandardCharsets.UTF_8);
    Matcher declared = PACKAGE.matcher(text);
    String prefix = declared.find() ? declared.group(1).replace('.', '/') + "/" : "";
    String name = source.getFileName().toString();
    String base = prefix + name.substring(0, name.lastIndexOf('.'));
    List<String> types = new ArrayList<>(List.of(base));
    if (name.endsWith(".kt")) {
      types.add(base + "Kt");
    }
    Matcher type = TYPE.matcher(text);
    while (type.find()) {
      types.add(prefix + type.group(1));
    }
    return types;
  }
}
