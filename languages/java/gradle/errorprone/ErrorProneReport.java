import com.sun.source.tree.*;
import com.sun.source.util.*;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.util.*;
import java.util.concurrent.*;
import java.util.regex.*;
import java.util.stream.*;
import java.util.zip.ZipFile;
import javax.lang.model.element.*;
import javax.tools.*;

/**
 * Compiles source sets with javac and Error Prone as its plugin and writes the diagnostics, and the checks that
 * crashed, as a JSON array. Usage: {@code ErrorProneReport <report.json> <checks.json> <arguments file>...}; the
 * report, the arguments files and the crash handling are described in docs/java-preset/error-prone-and-nullaway.md.
 * A failed compilation exits with status 1 and javac's errors on stderr. With {@code -Dnitpicker.errorprone.workers=N}
 * it splits each source set into up to N slices, compiled at once against the project's own classes. An arguments file
 * with {@code --narrowed} lists only part of its source set, which is compiled against the project's own classes too;
 * the engine step that wrote it has turned off, with project flags, the checks that do not need to run, Immutable among
 * them when the runner would not run it on the whole source set. The file lists the whole source set too, in
 * {@code --whole-source=} lines; a narrowed compile that reports an error is compiled again over all of it, since
 * processors that need the whole round may fail or write other files on a subset.
 */
public final class ErrorProneReport {
  private static final String SOURCES = "--sources";
  private static final String TEST_ONLY = "--test-only";
  private static final String NARROWED = "--narrowed";
  private static final String WHOLE_SOURCE = "--whole-source=";
  private static final String OWN_CLASSES = "--own-classes=";
  private static final String PROJECT_ARG = "--project-arg=";
  private static final String PROJECT_FLAG = "--errorprone-flag=";
  private static final String SKIP_GENERATED = "--skip-generated";
  private static final String GENERATED_ROOT = "--generated-root=";
  private static final String PROCESSOR_OUTPUT = "--processor-output=";
  private static final String EXCLUDED_PATHS = PROJECT_FLAG + "-XepExcludedPaths:";
  private static final String PATCH_LOCATION = PROJECT_FLAG + "-XepPatchLocation:";
  private static final String FIX_CHECKS = PROJECT_FLAG + "-XepNitpickerFixChecks:";
  private static final String PROCESSOR_PATH = "-processorpath";
  private static final String TOOL_PATH = "nitpicker.errorprone.toolPath";
  private static final List<String> MODULE_OPTIONS = List.of("--add-exports", "--add-modules", "--add-reads", "--patch-module");
  private static final List<String> NULLAWAY_OPTIONS =
      List.of("ExcludedFieldAnnotations", "ExternalInitAnnotations", "CustomInitializerAnnotations");
  private static final Pattern NAME = Pattern.compile("\"([^\"]+)\"");
  private static final Pattern JDK_MODULE = Pattern.compile("^--(?:add-exports|patch-module)=(?:java|jdk)\\.");
  private static final Pattern ADD_SUPPRESS_WARNINGS =
      Pattern.compile("(?m)^\\s*lombok\\.addSuppressWarnings\\s*=\\s*(\\w+)");
  private static final Pattern STOP_BUBBLING = Pattern.compile("(?m)^\\s*config\\.stopBubbling\\s*=\\s*true\\b");
  private static final String IMMUTABLE_CLASS = "com/google/errorprone/annotations/Immutable.class";
  private static final Pattern IMMUTABLE_USE =
      Pattern.compile("@(?:[\\w.]+\\.)?Immutable\\b|annotations\\.Immutable\\b");
  private static final Pattern CRASH = Pattern.compile("BugPattern: (\\w+)(?:[\\s\\S]*?Stack Trace:\\s*(.+))?");

  private static final int WORKERS = Math.max(1, Integer.getInteger("nitpicker.errorprone.workers", 1));
  private static final int SLICE_FILES = 40;
  private static final long DEADLINE = Long.getLong("nitpicker.errorprone.deadline", Long.MAX_VALUE);
  private static final long STARTED = System.currentTimeMillis();
  private static final String SKIPPED = "errorprone-skipped.txt";

  private static final java.lang.reflect.Method START = treeMethod("getStartPosition");
  private static final java.lang.reflect.Method PREFERRED = treeMethod("getPreferredPosition");
  private static final Map<String, Path> FIX_CHECK_CLASSES = new HashMap<>();
  private static final Map<String, int[]> LINE_STARTS = new ConcurrentHashMap<>();

  private ErrorProneReport() {}

  record ClassSpan(long start, long end, List<String> annotations) {}

  private record Job(Path argumentsFile, List<String> options, List<String> sources, long size, List<Job> whole) {}

  private record Outcome(List<String> entries, List<String> errors, Map<String, String> crashes) {}

  public static void main(String[] args) throws IOException {
    JavaCompiler compiler = ToolProvider.getSystemJavaCompiler();
    String checks = Files.readString(Path.of(args[1]), StandardCharsets.UTF_8);
    List<String> entries = new ArrayList<>();
    List<String> errors = new ArrayList<>();
    Map<String, String> crashes = new LinkedHashMap<>();
    List<Outcome> outcomes;
    try {
      List<Job> jobs = new ArrayList<>();
      for (int index = 2; index < args.length; index++) {
        jobs.addAll(jobs(compiler, Path.of(args[index]), checks));
      }
      outcomes = run(jobs);
    } finally {
      for (Path built : FIX_CHECK_CLASSES.values()) {
        try (Stream<Path> files = Files.walk(built)) {
          files.sorted(Comparator.reverseOrder()).forEach(file -> file.toFile().delete());
        }
      }
    }
    if (outcomes == null) {
      skipOutOfTime(Path.of(args[0]));
    }
    for (Outcome outcome : outcomes) {
      entries.addAll(outcome.entries());
      errors.addAll(outcome.errors());
      outcome.crashes().forEach(crashes::putIfAbsent);
    }
    entries.addAll(crashes.values());
    if (!errors.isEmpty()) {
      System.err.println(String.join("\n", errors));
      System.exit(1);
    }
    Files.writeString(Path.of(args[0]), "[" + String.join(",\n", entries) + "]\n", StandardCharsets.UTF_8);
  }

  static List<String> ownPackages(String classDirectories) throws IOException {
    List<String> packages = new ArrayList<>();
    for (Path root : Stream.of(classDirectories.split(java.io.File.pathSeparator)).filter(d -> !d.isEmpty())
        .map(Path::of).filter(Files::isDirectory).toList()) {
      try (Stream<Path> files = Files.walk(root)) {
        files.filter(file -> file.toString().endsWith(".class"))
            .map(file -> root.relativize(file.getParent()).toString().replace(java.io.File.separatorChar, '.'))
            .filter(name -> !name.isEmpty()).forEach(packages::add);
      }
    }
    List<String> sorted = packages.stream().distinct().sorted().toList();
    return sorted.stream()
        .filter(name -> sorted.stream().noneMatch(other -> name.startsWith(other + "."))).toList();
  }

  static List<String> namesIn(String checks, String key) {
    Matcher list = Pattern.compile("\"" + key + "\"\\s*:\\s*\\[([^\\]]*)\\]").matcher(checks);
    return list.find() ? NAME.matcher(list.group(1)).results().map(name -> name.group(1)).toList() : List.of();
  }

  static String pluginArgument(String checks, List<String> packages, boolean test, boolean lombokUnsuppressed,
      List<String> projectLines, boolean immutableInReach) {
    List<String> flags = new ArrayList<>(List.of("-Xplugin:ErrorProne", "-XepAllErrorsAsWarnings"));
    if (!immutableInReach) {
      flags.add("-Xep:Immutable:OFF");
    }
    if (test) {
      flags.add("-XepCompilingTestOnlyCode");
    }
    namesIn(checks, "enable").forEach(check -> flags.add("-Xep:" + check + ":WARN"));
    namesIn(checks, "disable").forEach(check -> flags.add("-Xep:" + check + ":OFF"));
    if (test) {
      namesIn(checks, "testOff").forEach(check -> flags.add("-Xep:" + check + ":OFF"));
    }
    if (lombokUnsuppressed) {
      namesIn(checks, "lombokUnsuppressedOff").forEach(check -> flags.add("-Xep:" + check + ":OFF"));
    }
    if (!packages.isEmpty()) {
      flags.add("-XepOpt:CheckReturnValue:Packages=" + String.join(",", packages));
    }
    if (test || packages.isEmpty()) {
      flags.add("-Xep:NullAway:OFF");
    } else {
      flags.add("-Xep:NullAway:WARN");
      flags.add("-XepOpt:NullAway:AnnotatedPackages=" + String.join(",", packages));
      NULLAWAY_OPTIONS.stream().filter(option -> !namesIn(checks, option).isEmpty()).forEach(option ->
          flags.add("-XepOpt:NullAway:" + option + "=" + String.join(",", namesIn(checks, option))));
    }
    projectLines.forEach(line -> flags.add(line.substring(PROJECT_FLAG.length())));
    return String.join(" ", flags);
  }

  static List<String> projectLines(List<String> head, String patchDirectory) {
    return head.stream().filter(line -> line.startsWith(PROJECT_FLAG) && !line.startsWith(FIX_CHECKS))
        .map(line -> line.startsWith(PATCH_LOCATION) && !line.endsWith(":IN_PLACE")
            ? line + "/" + patchDirectory : line)
        .toList();
  }

  /**
   * Adds an {@code -XepExcludedPaths} pattern for the {@code -s} folder, where annotation processors write sources
   * during this compile, and with {@code --skip-generated} for each {@code --generated-root=<dir>} line, joined with a
   * pattern the project declared. Findings in the {@code -s} folder could never be placed in the project. Error Prone
   * matches the pattern against the file's decoded path, and the plugin option is split at whitespace, so a
   * directory's own whitespace is written as a hexadecimal escape.
   */
  static List<String> withoutGenerated(List<String> head, List<String> lines) {
    int output = head.indexOf("-s") + 1;
    if (!head.contains(SKIP_GENERATED) && output == 0) {
      return lines;
    }
    List<String> kept = new ArrayList<>();
    List<String> patterns = new ArrayList<>();
    for (String line : lines) {
      if (line.startsWith(EXCLUDED_PATHS)) {
        patterns.add(line.substring(EXCLUDED_PATHS.length()));
      } else {
        kept.add(line);
      }
    }
    List<String> roots = new ArrayList<>(head.stream()
        .filter(line -> head.contains(SKIP_GENERATED) && line.startsWith(GENERATED_ROOT))
        .map(line -> pathPattern(line.substring(GENERATED_ROOT.length()))).toList());
    if (output > 0) {
      roots.add(pathPattern(head.get(output)));
    }
    if (!roots.isEmpty()) {
      patterns.add(".*(?:" + String.join("|", roots) + ")/.*");
    }
    if (!patterns.isEmpty()) {
      kept.add(EXCLUDED_PATHS + (patterns.size() == 1 ? patterns.get(0)
          : patterns.stream().map(pattern -> "(?:" + pattern + ")").collect(Collectors.joining("|"))));
    }
    return kept;
  }

  static String pathPattern(String directory) {
    StringBuilder pattern = new StringBuilder();
    directory.replace(java.io.File.separatorChar, '/').codePoints().forEach(point -> {
      if (Character.isWhitespace(point) || Character.isSpaceChar(point)) {
        pattern.append("\\x{").append(Integer.toHexString(point)).append('}');
      } else {
        if ("\\^$.*+?()[]{}|".indexOf(point) >= 0) {
          pattern.append('\\');
        }
        pattern.appendCodePoint(point);
      }
    });
    return pattern.toString();
  }

  /**
   * Compiles the fix-only checks of the {@code -XepNitpickerFixChecks:<folder>} flag against the processor path and
   * returns the folder holding their classes and service file, or null when the flag is absent. They run only in
   * the patch compile of --fix and are never part of the findings run.
   */
  static Path fixChecks(JavaCompiler compiler, List<String> head, Map<String, Path> built) throws IOException {
    Optional<String> flag = head.stream().filter(line -> line.startsWith(FIX_CHECKS)).findFirst();
    int path = head.indexOf(PROCESSOR_PATH) + 1;
    if (flag.isEmpty() || path == 0) {
      return null;
    }
    Path sources = Path.of(flag.get().substring(FIX_CHECKS.length()));
    String classpath = head.get(path);
    Path cached = built.get(sources + "|" + classpath);
    if (cached != null) {
      return cached;
    }
    Path output = Files.createTempDirectory("nitpicker-fix-checks");
    List<String> files;
    try (Stream<Path> walk = Files.walk(sources)) {
      files = walk.filter(file -> file.toString().endsWith(".java")).map(Path::toString).sorted().toList();
    }
    List<String> options = new ArrayList<>(List.of("-proc:none", "-d", output.toString(), "-classpath", classpath));
    for (String name : List.of("api", "file", "main", "model", "parser", "processing", "tree", "util", "code", "comp")) {
      options.add("--add-exports=jdk.compiler/com.sun.tools.javac." + name + "=ALL-UNNAMED");
    }
    DiagnosticCollector<JavaFileObject> diagnostics = new DiagnosticCollector<>();
    try (StandardJavaFileManager manager =
        compiler.getStandardFileManager(diagnostics, Locale.ROOT, StandardCharsets.UTF_8)) {
      if (!compiler.getTask(null, manager, diagnostics, options, null, manager.getJavaFileObjectsFromStrings(files))
          .call()) {
        throw new IOException("The fix checks do not compile: " + diagnostics.getDiagnostics());
      }
    }
    Path services = sources.resolve("META-INF");
    try (Stream<Path> walk = Files.walk(services)) {
      for (Path file : walk.filter(Files::isRegularFile).toList()) {
        Path target = output.resolve("META-INF").resolve(services.relativize(file).toString());
        Files.createDirectories(target.getParent());
        Files.copy(file, target);
      }
    }
    built.put(sources + "|" + classpath, output);
    return output;
  }

  static List<String> javacOptions(List<String> lines) {
    return javacOptions(lines, List.of());
  }

  static boolean isModuleDescriptor(String source) {
    return Path.of(source).endsWith("module-info.java");
  }

  static List<String> javacOptions(List<String> lines, List<String> sources) {
    List<String> options = new ArrayList<>();
    List<String> projectArgs = new ArrayList<>();
    Map<String, String> level = new HashMap<>();
    for (String line : lines) {
      Matcher form = Pattern.compile("^--(release|source|target)=(.+)$").matcher(line);
      if (line.startsWith(PROJECT_ARG)) {
        projectArgs.add(line.substring(PROJECT_ARG.length()));
      } else if (form.matches()) {
        level.put(form.group(1), form.group(2));
      } else if (!line.equals(TEST_ONLY) && !line.equals(NARROWED) && !line.equals(SKIP_GENERATED)
          && !line.startsWith(GENERATED_ROOT) && !line.startsWith(PROCESSOR_OUTPUT)
          && !line.startsWith(OWN_CLASSES) && !line.startsWith(PROJECT_FLAG) && !line.startsWith(WHOLE_SOURCE)) {
        options.add(line);
      }
    }
    List<String> passed = normalized(projectArgs).stream().filter(ErrorProneReport::kept).toList();
    options.addAll(passed);
    String release = level.get("release");
    if (release != null && passed.stream().noneMatch(arg -> JDK_MODULE.matcher(arg).find())) {
      options.addAll(List.of("--release", release));
    } else {
      for (String form : List.of("source", "target")) {
        String value = release != null ? release : level.get(form);
        if (value != null) {
          options.addAll(List.of("-" + form, value));
        }
      }
    }
    if (options.stream().noneMatch(option -> option.startsWith("--module-source-path"))
        && sources.stream().noneMatch(ErrorProneReport::isModuleDescriptor)) {
      options.addAll(List.of("-sourcepath", ""));
    }
    return options;
  }

  static boolean isFile(JavaFileObject source) {
    return "file".equals(source.toUri().getScheme());
  }

  static String sourcePath(JavaFileObject source) {
    return isFile(source) ? Path.of(source.toUri()).toString() : source.toUri().toString();
  }

  private static List<String> normalized(List<String> args) {
    List<String> joined = new ArrayList<>();
    for (int index = 0; index < args.size(); index++) {
      String argument = args.get(index);
      boolean pair = MODULE_OPTIONS.contains(argument) || argument.equals("--add-opens");
      joined.add(pair && index + 1 < args.size() ? argument + "=" + args.get(++index) : argument);
    }
    return joined;
  }

  private static boolean kept(String argument) {
    return argument.equals("--enable-preview") || argument.startsWith("-A")
        || MODULE_OPTIONS.stream().anyMatch(option -> argument.startsWith(option + "="));
  }

  static List<String> lombokUnsuppressed(List<String> sources) throws IOException {
    Map<Path, Boolean> directories = new HashMap<>();
    for (Path directory : sources.stream().map(source -> Path.of(source).toAbsolutePath().getParent()).toList()) {
      if (!directories.containsKey(directory)) {
        directories.put(directory, unsuppressedIn(directory));
      }
    }
    return sources.stream().filter(source -> directories.get(Path.of(source).toAbsolutePath().getParent())).toList();
  }

  private static boolean unsuppressedIn(Path directory) throws IOException {
    for (Path current = directory; current != null; current = current.getParent()) {
      Path config = current.resolve("lombok.config");
      String text = Files.isRegularFile(config) ? new String(Files.readAllBytes(config), StandardCharsets.UTF_8) : "";
      Matcher setting = ADD_SUPPRESS_WARNINGS.matcher(text);
      if (setting.find() || STOP_BUBBLING.matcher(text).find()) {
        return setting.find(0) && setting.group(1).equalsIgnoreCase("false");
      }
    }
    return false;
  }

  /**
   * The arguments with Error Prone's own jars first on the processor path. Gradle resolves them only when some
   * arguments file keeps sources, and passes them in this property instead of writing them into every file.
   */
  static List<String> withTools(List<String> head, String tools) {
    List<String> options = new ArrayList<>(head);
    if (tools.isEmpty()) {
      return options;
    }
    int at = options.indexOf(PROCESSOR_PATH) + 1;
    if (at == 0) {
      options.addAll(0, List.of(PROCESSOR_PATH, tools));
    } else {
      String own = options.get(at);
      options.set(at, own.isEmpty() ? tools : tools + java.io.File.pathSeparator + own);
    }
    return options;
  }

  /** The sources of the whole source set that a narrowed arguments file names, or none for any other file. */
  static List<String> wholeSources(List<String> head) {
    return head.contains(NARROWED)
        ? head.stream().filter(line -> line.startsWith(WHOLE_SOURCE)).map(line -> line.substring(WHOLE_SOURCE.length()))
            .toList()
        : List.of();
  }

  private static List<Job> jobs(JavaCompiler compiler, Path argumentsFile, String checks) throws IOException {
    List<String> lines = Files.readAllLines(argumentsFile, StandardCharsets.UTF_8);
    int separator = lines.indexOf(SOURCES);
    List<String> head = withTools(lines.subList(0, separator), System.getProperty(TOOL_PATH, ""));
    List<String> sources = lines.subList(separator + 1, lines.size());
    List<String> whole = wholeSources(head);
    List<Job> wholeJobs = whole.isEmpty() ? List.of()
        : jobs(compiler, argumentsFile, checks, head.stream().filter(line -> !line.equals(NARROWED)).toList(), whole,
            List.of());
    return jobs(compiler, argumentsFile, checks, head, sources, wholeJobs);
  }

  private static List<Job> jobs(JavaCompiler compiler, Path argumentsFile, String checks, List<String> head,
      List<String> sources, List<Job> wholeJobs) throws IOException {
    String ownClasses = head.stream().filter(line -> line.startsWith(OWN_CLASSES)).findFirst()
        .orElse(OWN_CLASSES).substring(OWN_CLASSES.length());
    Path fixChecks = fixChecks(compiler, head, FIX_CHECK_CLASSES);
    List<String> unsuppressed = lombokUnsuppressed(sources);
    List<String> others = sources.stream().filter(source -> !unsuppressed.contains(source)).toList();
    boolean narrowed = head.contains(NARROWED);
    boolean immutable = narrowed || immutableInReach(javacOptions(head, sources), sources);
    List<Job> jobs = new ArrayList<>();
    List<List<String>> groups = Stream.of(others, unsuppressed).filter(list -> !list.isEmpty()).toList();
    for (List<String> group : groups) {
      List<List<String>> slices = slices(group);
      for (int slice = 0; slice < slices.size(); slice++) {
        List<String> files = slices.get(slice);
        List<String> options = javacOptions(head, sources);
        if (groups.size() > 1 || slices.size() > 1) {
          ownOutput(options, (group == unsuppressed ? "lombok-" : "slice-") + slice);
        }
        if (fixChecks != null) {
          int processors = options.indexOf(PROCESSOR_PATH) + 1;
          options.set(processors, options.get(processors) + java.io.File.pathSeparator + fixChecks);
        }
        int classpath = options.indexOf("-classpath") + 1;
        boolean part = narrowed || files.size() < sources.size();
        if (part && classpath == 0) {
          options.addAll(List.of("-classpath", ownClasses));
        } else if (part) {
          options.set(classpath, options.get(classpath) + java.io.File.pathSeparator + ownClasses);
        }
        String patchDirectory = Integer.toHexString(argumentsFile.toAbsolutePath().normalize().toString().hashCode())
            + (group == unsuppressed ? "-lombok" : "") + (slices.size() > 1 ? "-" + slice : "");
        options.add(pluginArgument(checks, ownPackages(ownClasses), head.contains(TEST_ONLY),
            group == unsuppressed, withoutGenerated(head, projectLines(head, patchDirectory)), immutable));
        jobs.add(new Job(argumentsFile, options, files, bytes(files), wholeJobs));
      }
    }
    return jobs;
  }

  /**
   * Moves a job's {@code -d} and {@code -s} folders into a subfolder of their own. Jobs run at once, and annotation
   * processors that merge an index file in the class output would otherwise read each other's half-written files.
   */
  static void ownOutput(List<String> options, String job) throws IOException {
    for (String flag : List.of("-d", "-s")) {
      int at = options.indexOf(flag) + 1;
      if (at > 0) {
        Path folder = Path.of(options.get(at)).resolve(job);
        Files.createDirectories(folder);
        options.set(at, folder.toString());
      }
    }
  }

  /**
   * Splits a group into slices of about equal size in bytes, at most WORKERS and at least SLICE_FILES files each. A
   * module compile stays whole, since only the slice with its module-info.java would compile as the module.
   */
  static List<List<String>> slices(List<String> sources) throws IOException {
    int count = Math.min(WORKERS, sources.size() / SLICE_FILES);
    if (count <= 1 || sources.stream().anyMatch(ErrorProneReport::isModuleDescriptor)) {
      return List.of(sources);
    }
    double share = (double) bytes(sources) / count;
    List<List<String>> slices = new ArrayList<>();
    List<String> current = new ArrayList<>();
    long filled = 0;
    for (String source : sources) {
      current.add(source);
      filled += Files.size(Path.of(source));
      if (slices.size() < count - 1 && filled >= share * (slices.size() + 1)) {
        slices.add(current);
        current = new ArrayList<>();
      }
    }
    if (!current.isEmpty()) {
      slices.add(current);
    }
    return slices;
  }

  /**
   * Whether Error Prone's Immutable check can find anything: only when its annotation is on the class or module path,
   * or the sources name it. The check walks every supertype of every class, which takes minutes on deep interface
   * hierarchies, so it is turned off when it cannot match.
   */
  static boolean immutableInReach(List<String> options, List<String> sources) throws IOException {
    for (String flag : List.of("-classpath", "--module-path")) {
      int at = options.indexOf(flag) + 1;
      for (String entry : at == 0 ? new String[0] : options.get(at).split(java.io.File.pathSeparator)) {
        if (!entry.isEmpty() && holdsImmutable(Path.of(entry))) {
          return true;
        }
      }
    }
    for (String source : sources) {
      String text = new String(Files.readAllBytes(Path.of(source)), StandardCharsets.ISO_8859_1);
      if (IMMUTABLE_USE.matcher(text).find()) {
        return true;
      }
    }
    return false;
  }

  private static boolean holdsImmutable(Path entry) {
    if (Files.isDirectory(entry)) {
      return Files.exists(entry.resolve(IMMUTABLE_CLASS));
    }
    if (!Files.isRegularFile(entry)) {
      return false;
    }
    try (ZipFile jar = new ZipFile(entry.toFile())) {
      return jar.getEntry(IMMUTABLE_CLASS) != null;
    } catch (IOException e) {
      return true;
    }
  }

  private static long bytes(List<String> sources) throws IOException {
    long total = 0;
    for (String source : sources) {
      total += Files.size(Path.of(source));
    }
    return total;
  }

  /**
   * Writes an empty report and the reason Error Prone was stopped at {@code -Dnitpicker.errorprone.deadline}, so only
   * its own findings are lost, and exits, since javac's threads do not stop on interrupt.
   */
  private static void skipOutOfTime(Path report) throws IOException {
    long minutes = Math.max(1, (System.currentTimeMillis() - STARTED) / 60_000);
    String unit = minutes == 1 ? " minute" : " minutes";
    Files.writeString(report.resolveSibling(SKIPPED), "it was stopped after " + minutes + unit + ", at the time limit "
        + "of the run; NITPICKER_MAVEN_TIMEOUT_MINUTES or NITPICKER_GRADLE_TIMEOUT_MINUTES give it more time\n",
        StandardCharsets.UTF_8);
    Files.writeString(report, "[]\n", StandardCharsets.UTF_8);
    System.exit(0);
  }

  /**
   * Compiles the jobs, the largest first, on WORKERS threads and returns their outcomes in the jobs' order, or null
   * when they are not done by the deadline.
   */
  private static List<Outcome> run(List<Job> jobs) throws IOException {
    ExecutorService pool = Executors.newFixedThreadPool(Math.max(1, Math.min(WORKERS, jobs.size())));
    try {
      Map<Job, Future<Outcome>> started = new IdentityHashMap<>();
      for (Job job : jobs.stream().sorted(Comparator.comparingLong(Job::size).reversed()).toList()) {
        started.put(job, pool.submit(() -> outcome(job)));
      }
      List<Outcome> outcomes = new ArrayList<>();
      for (Job job : jobs) {
        outcomes.add(started.get(job).get(Math.max(0, DEADLINE - System.currentTimeMillis()), TimeUnit.MILLISECONDS));
      }
      return outcomes;
    } catch (TimeoutException e) {
      return null;
    } catch (InterruptedException e) {
      Thread.currentThread().interrupt();
      throw new IOException(e);
    } catch (ExecutionException e) {
      throw e.getCause() instanceof IOException io ? io : new IOException(e.getCause());
    } finally {
      pool.shutdownNow();
    }
  }

  private static Outcome outcome(Job job) throws IOException {
    Outcome narrowed = compiled(job);
    if (narrowed.errors().isEmpty() || job.whole().isEmpty()) {
      return narrowed;
    }
    Outcome whole = new Outcome(new ArrayList<>(), new ArrayList<>(), new LinkedHashMap<>());
    for (Job part : job.whole()) {
      Outcome outcome = compiled(part);
      whole.entries().addAll(outcome.entries());
      whole.errors().addAll(outcome.errors());
      outcome.crashes().forEach(whole.crashes()::putIfAbsent);
    }
    return whole;
  }

  private static Outcome compiled(Job job) throws IOException {
    Outcome outcome = new Outcome(new ArrayList<>(), new ArrayList<>(), new LinkedHashMap<>());
    if (failedSilently(ToolProvider.getSystemJavaCompiler(), job.options(), job.sources(), outcome.entries(),
        outcome.errors(), outcome.crashes())) {
      outcome.errors().add("javac failed on " + job.argumentsFile() + " without reporting an error");
    } else if (outcome.errors().isEmpty() && !outcome.crashes().isEmpty()) {
      outcome.entries().addAll(crashedChecksElsewhere(job, outcome.crashes()));
    }
    return outcome;
  }

  /**
   * The findings of the checks that crashed, on the files they did not crash on. The compile that turned them off
   * kept the other checks' findings; this one runs only the crashed checks with the files they crashed on excluded,
   * so a check that crashes on one declaration still checks the rest of the source set. A file it crashes on in
   * this compile is excluded too and noted in {@code crashes}.
   */
  private static List<String> crashedChecksElsewhere(Job job, Map<String, String> crashes) throws IOException {
    while (true) {
      List<String> options = new ArrayList<>(job.options());
      options.set(options.size() - 1, onlyCrashedChecks(options.getLast(), crashes.keySet()));
      List<String> entries = new ArrayList<>();
      Map<String, String> again = new LinkedHashMap<>();
      failedSilently(ToolProvider.getSystemJavaCompiler(), options, job.sources(), entries, new ArrayList<>(), again);
      again.keySet().removeAll(crashes.keySet());
      if (again.isEmpty()) {
        Set<String> checks = crashes.keySet().stream().map(ErrorProneReport::crashedCheck).collect(Collectors.toSet());
        return entries.stream()
            .filter(entry -> checks.stream().anyMatch(check -> entry.contains("\"message\":\"[" + check + "]")))
            .toList();
      }
      again.forEach(crashes::putIfAbsent);
    }
  }

  /**
   * The plugin argument with only the crashed checks on, at warning level, and the files they crashed on added to
   * the excluded paths. Every {@code -Xep:<Check>} level goes, since Error Prone applies them after
   * {@code -XepDisableAllChecks}.
   */
  static String onlyCrashedChecks(String plugin, Collection<String> crashed) {
    List<String> flags = new ArrayList<>();
    List<String> excluded = new ArrayList<>();
    for (String flag : plugin.split(" ")) {
      if (flag.startsWith("-XepExcludedPaths:")) {
        excluded.add("(?:" + flag.substring("-XepExcludedPaths:".length()) + ")");
      } else if (!flag.startsWith("-Xep:")) {
        flags.add(flag);
      }
    }
    flags.add("-XepDisableAllChecks");
    crashed.stream().map(ErrorProneReport::crashedCheck).distinct()
        .forEach(check -> flags.add("-Xep:" + check + ":WARN"));
    crashed.stream().map(key -> pathPattern(key.substring(key.indexOf(' ') + 1))).distinct()
        .forEach(file -> excluded.add("(?:" + file + ")"));
    flags.add("-XepExcludedPaths:" + String.join("|", excluded));
    return String.join(" ", flags);
  }

  /** The check of a {@code crashes} key, {@code <check> <path of the file it crashed on>}. */
  private static String crashedCheck(String key) {
    return key.substring(0, key.indexOf(' '));
  }

  private static boolean failedSilently(JavaCompiler compiler, List<String> options, List<String> sources,
      List<String> entries, List<String> errors, Map<String, String> crashes) throws IOException {
    List<String> run = new ArrayList<>(options);
    run.set(run.size() - 1, run.getLast() + crashes.keySet().stream().map(key -> " -Xep:" + crashedCheck(key) + ":OFF")
        .distinct().collect(Collectors.joining()));
    DiagnosticCollector<JavaFileObject> collected = new DiagnosticCollector<>();
    List<Diagnostic<? extends JavaFileObject>> diagnostics;
    boolean compiled;
    Map<String, List<ClassSpan>> classes = new HashMap<>();
    Map<String, Map<Long, Long>> ends = run.getLast().contains("-XepPatchChecks:") ? new HashMap<>() : null;
    try (StandardJavaFileManager files = compiler.getStandardFileManager(collected, Locale.ROOT,
        run.contains("-encoding") ? null : StandardCharsets.UTF_8)) {
      JavacTask task = (JavacTask) compiler.getTask(
          null, files, collected, run, null, files.getJavaFileObjectsFromStrings(sources));
      recordClasses(task, classes, ends);
      Map<String, Added> generated = lombokOnPath(run) ? recordGenerated(task, parseOptions(run)) : Map.of();
      compiled = task.call();
      diagnostics = outsideGenerated(collected.getDiagnostics(), generated);
    }
    int foundBefore = entries.size();
    int errorsBefore = errors.size();
    int crashesBefore = crashes.size();
    for (Diagnostic<? extends JavaFileObject> diagnostic : diagnostics) {
      String code = diagnostic.getCode() == null ? "" : diagnostic.getCode();
      Matcher crash = CRASH.matcher(diagnostic.getMessage(Locale.ROOT));
      if (code.endsWith(".error.prone") && diagnostic.getSource() != null && isFile(diagnostic.getSource())) {
        entries.add(entry(diagnostic, classes, ends));
      } else if (code.endsWith(".error.prone.crash") && diagnostic.getSource() != null && crash.find()) {
        crashes.putIfAbsent(crash.group(1) + " " + diagnostic.getSource().toUri().getPath(), "{\"crash\":"
            + json(crash.group(1)) + ",\"cause\":" + json(Objects.toString(crash.group(2), "").strip()) + ","
            + entry(diagnostic, Map.of(), null).substring(1));
      } else if (diagnostic.getKind() == Diagnostic.Kind.ERROR) {
        errors.add(location(diagnostic) + diagnostic.getMessage(Locale.ROOT));
      }
    }
    if (crashes.size() > crashesBefore) {
      entries.subList(foundBefore, entries.size()).clear();
      errors.subList(errorsBefore, errors.size()).clear();
      return failedSilently(compiler, options, sources, entries, errors, crashes);
    }
    return !compiled && errors.size() == errorsBefore;
  }

  /** Whether Lombok is on the processor path: a jar there whose manifest names a Lombok version. */
  static boolean lombokOnPath(List<String> options) {
    int at = options.indexOf(PROCESSOR_PATH) + 1;
    if (at == 0 || at >= options.size()) {
      return false;
    }
    for (String entry : options.get(at).split(java.io.File.pathSeparator)) {
      if (entry.endsWith(".jar") && Files.isRegularFile(Path.of(entry))) {
        try (java.util.jar.JarFile jar = new java.util.jar.JarFile(entry)) {
          java.util.jar.Manifest manifest = jar.getManifest();
          if (manifest != null && manifest.getMainAttributes().getValue("Lombok-Version") != null) {
            return true;
          }
        } catch (IOException unreadable) {
          continue;
        }
      }
    }
    return false;
  }

  /**
   * What processors added to a source file. {@code places}: the positions of added trees, those whose kind, start and
   * preferred position a plain parse of the file does not give; a position maps to false where only added trees sit,
   * to true where a written tree has its preferred position there too. Trees inside a member that carries
   * {@code @SuppressWarnings("all")} are left out, since Error Prone reports nothing inside it. {@code moved}: the added
   * members marked as generated ({@code @lombok.Generated} or {@code @SuppressWarnings("all")}) get a preferred
   * position of their own, a whitespace offset, while Error Prone checks the file, so a finding on one of them is not
   * taken for one on the written tree they share a position with; it maps that offset to the member's own position.
   */
  record Added(Map<Long, Boolean> places, Map<Long, Long> moved) {}

  private static final Added NOTHING_ADDED = new Added(Map.of(), Map.of());
  private static final java.lang.reflect.Field POSITION = treeField("pos");

  /**
   * Per source file, what processors added to it ({@link Added}), recorded when javac has analyzed all its classes and
   * just before Error Prone checks it; the moved members get their positions back right after Error Prone's check.
   */
  static Map<String, Added> recordGenerated(JavacTask task, List<String> options) {
    Map<String, Added> generated = new HashMap<>();
    Map<CompilationUnitTree, Set<Tree>> seen = new IdentityHashMap<>();
    Map<CompilationUnitTree, List<Map.Entry<Tree, Integer>>> moves = new IdentityHashMap<>();
    Trees trees = Trees.instance(task);
    TaskListener restore = new TaskListener() {
      @Override
      public void finished(TaskEvent event) {
        CompilationUnitTree unit = event.getCompilationUnit();
        if (event.getKind() == TaskEvent.Kind.ANALYZE && unit != null && analyzed(unit, seen)) {
          moved(moves.remove(unit));
        }
      }

      @Override
      public void started(TaskEvent event) {
        if (event.getKind() == TaskEvent.Kind.GENERATE) {
          moves.values().forEach(ErrorProneReport::moved);
          moves.clear();
        }
      }
    };
    task.addTaskListener(
        new TaskListener() {
          private boolean restoring;

          @Override
          public void started(TaskEvent event) {
            if (!restoring) {
              restoring = true;
              task.addTaskListener(restore);
            }
          }

          @Override
          public void finished(TaskEvent event) {
            CompilationUnitTree unit = event.getCompilationUnit();
            if (event.getKind() != TaskEvent.Kind.ANALYZE || unit == null || !isFile(unit.getSourceFile())) {
              return;
            }
            TreePath path = event.getTypeElement() == null ? null : trees.getPath(event.getTypeElement());
            seen.computeIfAbsent(unit, key -> Collections.newSetFromMap(new IdentityHashMap<>()))
                .add(path == null ? unit : path.getLeaf());
            if (analyzed(unit, seen) && !generated.containsKey(sourcePath(unit.getSourceFile()))) {
              List<Map.Entry<Tree, Integer>> undo = new ArrayList<>();
              generated.put(sourcePath(unit.getSourceFile()), added(unit, options, undo));
              moves.put(unit, undo);
            }
          }
        });
    return generated;
  }

  /** Whether javac has analyzed every class of the unit: Error Prone checks the unit then. */
  private static boolean analyzed(CompilationUnitTree unit, Map<CompilationUnitTree, Set<Tree>> seen) {
    Set<Tree> done = seen.getOrDefault(unit, Set.of());
    return done.contains(unit) || unit.getTypeDecls().stream()
        .filter(declaration -> declaration.getKind() != Tree.Kind.EMPTY_STATEMENT && declaration.getKind() != Tree.Kind.IMPORT)
        .allMatch(done::contains);
  }

  private static void moved(List<Map.Entry<Tree, Integer>> undo) {
    if (undo != null) {
      undo.forEach(move -> setPosition(move.getKey(), move.getValue()));
    }
  }

  /** The options of a compile that decide how a file parses: language level, preview and encoding. */
  static List<String> parseOptions(List<String> options) {
    List<String> kept = new ArrayList<>(List.of("-proc:none"));
    for (int index = 0; index < options.size(); index++) {
      String option = options.get(index);
      if (List.of("--release", "-source", "--source", "-encoding").contains(option) && index + 1 < options.size()) {
        kept.addAll(List.of(option, options.get(++index)));
      } else if (option.startsWith("--release=") || option.startsWith("--source=") || option.equals("--enable-preview")) {
        kept.add(option);
      }
    }
    return kept;
  }

  private static Added added(CompilationUnitTree unit, List<String> options, List<Map.Entry<Tree, Integer>> undo) {
    Set<String> written = new HashSet<>();
    CharSequence text;
    JavacTask plain = (JavacTask) ToolProvider.getSystemJavaCompiler()
        .getTask(null, null, diagnostic -> { }, options, null, List.of(unit.getSourceFile()));
    try {
      text = unit.getSourceFile().getCharContent(true);
      for (CompilationUnitTree parsed : plain.parse()) {
        new TreeScanner<Void, Void>() {
          @Override
          public Void scan(Tree tree, Void unused) {
            if (tree != null) {
              written.add(treeKey(tree));
            }
            return super.scan(tree, unused);
          }
        }.scan(parsed, null);
      }
    } catch (IOException unreadable) {
      return NOTHING_ADDED;
    }
    PrimitiveIterator.OfInt free = freeOffsets(text);
    Set<Long> added = new HashSet<>();
    Set<Long> hand = new HashSet<>();
    Map<Long, Long> moved = new HashMap<>();
    new TreePathScanner<Void, Boolean>() {
      @Override
      public Void scan(Tree tree, Boolean quiet) {
        if (tree == null) {
          return null;
        }
        boolean member = getCurrentPath() != null && getCurrentPath().getLeaf() instanceof ClassTree;
        if (written.contains(treeKey(tree))) {
          if (tree.getKind() != Tree.Kind.MODIFIERS && tree.getKind() != Tree.Kind.ANNOTATION) {
            hand.add(position(tree, PREFERRED));
          }
        } else if (member && marked(tree, "lombok.Generated") && free.hasNext()
            && move(tree, free.nextInt(), moved, undo, written)) {
          added.add(position(tree, START));
        } else if (!quiet) {
          LongStream.of(position(tree, START), position(tree, PREFERRED)).filter(at -> at >= 0).forEach(added::add);
        }
        return super.scan(tree, quiet || marked(tree, null));
      }
    }.scan(new TreePath(unit), false);
    Map<Long, Boolean> places = new HashMap<>();
    added.forEach(at -> places.put(at, hand.contains(at)));
    return new Added(places, moved);
  }

  /**
   * Gives an added member its own position, unless its start position depends on it. Its start stays where it was and
   * counts as added: Error Prone reports some findings, such as those on a copied doc comment, at the start. The added
   * trees inside it that share its position, such as the parameters and statements of a generated method, move with
   * it when their start stays: the parameters of a generated method.
   */
  private static boolean move(
      Tree tree, int at, Map<Long, Long> moved, List<Map.Entry<Tree, Integer>> undo, Set<String> written) {
    long start = position(tree, START);
    int own = (int) position(tree, PREFERRED);
    List<Tree> inside = sharing(tree, own, written);
    setPosition(tree, at);
    if (position(tree, START) != start) {
      setPosition(tree, own);
      return false;
    }
    moved.put((long) at, (long) own);
    undo.add(Map.entry(tree, own));
    for (Tree child : inside) {
      long childStart = position(child, START);
      setPosition(child, at);
      if (position(child, START) != childStart || position(tree, START) != start) {
        setPosition(child, own);
      } else {
        undo.add(Map.entry(child, own));
      }
    }
    return true;
  }

  /**
   * The added parameters of a generated method that share its position. Other trees inside it stay: Error Prone reads
   * source ranges of statements and expressions from their position, so a moved one breaks its fixes.
   */
  private static List<Tree> sharing(Tree member, int own, Set<String> written) {
    if (!(member instanceof MethodTree method)) {
      return List.of();
    }
    return method.getParameters().stream()
        .filter(parameter -> !written.contains(treeKey(parameter)) && pos(parameter) == own)
        .collect(Collectors.toCollection(ArrayList::new));
  }

  private static int pos(Tree tree) {
    try {
      return POSITION.getInt(tree);
    } catch (ReflectiveOperationException unreachable) {
      throw new IllegalStateException(unreachable);
    }
  }

  /**
   * The offsets a moved member can take, the last first: whitespace between tokens, outside comments and literals, so
   * no finding on written code, not even one a doc comment check reports inside a comment, sits at one.
   */
  static PrimitiveIterator.OfInt freeOffsets(CharSequence source) {
    String text = source.toString();
    List<Integer> free = new ArrayList<>();
    int length = text.length();
    int at = 0;
    while (at < length) {
      char character = text.charAt(at);
      char next = at + 1 < length ? text.charAt(at + 1) : 0;
      if (character == '/' && next == '/') {
        while (at < length && text.charAt(at) != '\n' && text.charAt(at) != '\r') {
          at++;
        }
      } else if (character == '/' && next == '*') {
        int end = text.indexOf("*/", at + 2);
        at = end < 0 ? length : end + 2;
      } else if (character == '"' || character == '\'') {
        at = afterLiteral(text, at);
      } else {
        if (Character.isWhitespace(character) && at > 0 && Character.isWhitespace(text.charAt(at - 1))) {
          free.add(at);
        }
        at++;
      }
    }
    Collections.reverse(free);
    return free.stream().mapToInt(Integer::intValue).iterator();
  }

  /** The offset after the string, character or text block literal that starts at {@code at}. */
  private static int afterLiteral(CharSequence text, int at) {
    char quote = text.charAt(at);
    boolean block = quote == '"' && text.length() >= at + 3 && "\"\"\"".contentEquals(text.subSequence(at, at + 3));
    int index = at + (block ? 3 : 1);
    while (index < text.length()) {
      char character = text.charAt(index);
      if (character == '\\') {
        index += 2;
      } else if (block && "\"\"\"".contentEquals(text.subSequence(index, Math.min(text.length(), index + 3)))) {
        return index + 3;
      } else if (!block && (character == quote || character == '\n' || character == '\r')) {
        return index + 1;
      } else {
        index++;
      }
    }
    return text.length();
  }

  /**
   * Whether a declaration carries {@code @SuppressWarnings("all")}, or the annotation named {@code also}: the marks
   * Lombok puts on what it writes.
   */
  private static boolean marked(Tree tree, String also) {
    ModifiersTree modifiers = tree instanceof ClassTree type ? type.getModifiers()
        : tree instanceof MethodTree method ? method.getModifiers()
        : tree instanceof VariableTree variable ? variable.getModifiers() : null;
    return modifiers != null && modifiers.getAnnotations().stream().map(Object::toString).anyMatch(annotation ->
        (annotation.contains("SuppressWarnings") && annotation.contains("\"all\""))
            || (also != null && annotation.startsWith("@" + also)));
  }

  private static String treeKey(Tree tree) {
    return tree.getKind() + ":" + position(tree, START) + ":" + position(tree, PREFERRED);
  }

  private static long position(Tree tree, java.lang.reflect.Method position) {
    try {
      return ((Number) position.invoke(tree)).longValue();
    } catch (ReflectiveOperationException unreachable) {
      throw new IllegalStateException(unreachable);
    }
  }

  private static java.lang.reflect.Field treeField(String name) {
    try {
      return Class.forName("com.sun.tools.javac.tree.JCTree").getField(name);
    } catch (ReflectiveOperationException missing) {
      throw new IllegalStateException(missing);
    }
  }

  private static void setPosition(Tree tree, int at) {
    try {
      POSITION.setInt(tree, at);
    } catch (ReflectiveOperationException unreachable) {
      throw new IllegalStateException(unreachable);
    }
  }

  private static java.lang.reflect.Method treeMethod(String name) {
    try {
      return Class.forName("com.sun.tools.javac.tree.JCTree").getMethod(name);
    } catch (ReflectiveOperationException missing) {
      throw new IllegalStateException(missing);
    }
  }

  /**
   * The diagnostics without Error Prone's findings at a position only processor-added trees hold, or on a member a
   * processor added ({@link Added}). NullAway's stay, those on a moved member at its own position: a field a generated
   * constructor leaves uninitialized is fixed in the written code.
   */
  static List<Diagnostic<? extends JavaFileObject>> outsideGenerated(
      List<Diagnostic<? extends JavaFileObject>> diagnostics, Map<String, Added> generated) {
    List<Diagnostic<? extends JavaFileObject>> kept = new ArrayList<>();
    for (Diagnostic<? extends JavaFileObject> diagnostic : diagnostics) {
      boolean found = diagnostic.getCode() != null && diagnostic.getCode().endsWith(".error.prone")
          && diagnostic.getSource() != null && isFile(diagnostic.getSource());
      Added added = found ? generated.getOrDefault(sourcePath(diagnostic.getSource()), NOTHING_ADDED) : NOTHING_ADDED;
      boolean nullAway = diagnostic.getMessage(Locale.ROOT).startsWith("[NullAway]");
      Long own = added.moved().get(diagnostic.getPosition());
      if (own != null) {
        if (nullAway) {
          kept.add(movedTo(diagnostic, own));
        }
      } else if (nullAway || added.places().get(diagnostic.getPosition()) != Boolean.FALSE) {
        kept.add(diagnostic);
      }
    }
    return kept;
  }

  /** The diagnostic at another position of its file, with javac's line and column (tabs to multiples of 8). */
  static Diagnostic<JavaFileObject> movedTo(Diagnostic<? extends JavaFileObject> diagnostic, long at) {
    long line = 1;
    long column = 0;
    try {
      CharSequence text = diagnostic.getSource().getCharContent(true);
      for (int index = 0; index < at && index < text.length(); index++) {
        char character = text.charAt(index);
        boolean pair = character == '\r' && index + 1 < text.length() && text.charAt(index + 1) == '\n';
        if (character == '\n' || (character == '\r' && !pair)) {
          line++;
          column = 0;
        } else if (!pair) {
          column = character == '\t' ? column / 8 * 8 + 8 : column + 1;
        }
      }
    } catch (IOException unreadable) {
      return movedTo(diagnostic, at, diagnostic.getLineNumber(), diagnostic.getColumnNumber());
    }
    return movedTo(diagnostic, at, line, column + 1);
  }

  private static Diagnostic<JavaFileObject> movedTo(
      Diagnostic<? extends JavaFileObject> diagnostic, long at, long line, long column) {
    return new Diagnostic<>() {
      @Override public Kind getKind() { return diagnostic.getKind(); }
      @Override public JavaFileObject getSource() { return diagnostic.getSource(); }
      @Override public long getPosition() { return at; }
      @Override public long getStartPosition() { return at; }
      @Override public long getEndPosition() { return at; }
      @Override public long getLineNumber() { return line; }
      @Override public long getColumnNumber() { return column; }
      @Override public String getCode() { return diagnostic.getCode(); }
      @Override public String getMessage(Locale locale) { return diagnostic.getMessage(locale); }
      @Override public String toString() {
        return getSource().getName() + ":" + line + ": " + getKind().toString().toLowerCase(Locale.ROOT) + ": "
            + getMessage(Locale.ROOT);
      }
    };
  }

  static void recordClasses(JavacTask task, Map<String, List<ClassSpan>> classes) {
    recordClasses(task, classes, null);
  }

  private static void recordClasses(
      JavacTask task, Map<String, List<ClassSpan>> classes, Map<String, Map<Long, Long>> ends) {
    Trees trees = Trees.instance(task);
    task.addTaskListener(
        new TaskListener() {
          @Override
          public void finished(TaskEvent event) {
            TreePath top = event.getTypeElement() == null ? null : trees.getPath(event.getTypeElement());
            if (event.getKind() != TaskEvent.Kind.ANALYZE || top == null
                || !isFile(top.getCompilationUnit().getSourceFile())) {
              return;
            }
            CompilationUnitTree unit = top.getCompilationUnit();
            String path = sourcePath(unit.getSourceFile());
            List<ClassSpan> spans = classes.computeIfAbsent(path, file -> new ArrayList<>());
            Map<Long, Long> statements = ends == null ? null : ends.computeIfAbsent(path, file -> new HashMap<>());
            SourcePositions at = trees.getSourcePositions();
            new TreePathScanner<Void, Void>() {
              @Override
              public Void scan(Tree tree, Void unused) {
                if (statements != null && tree instanceof StatementTree && !(tree instanceof ClassTree)) {
                  statements.merge(at.getStartPosition(unit, tree), at.getEndPosition(unit, tree), Math::max);
                }
                return super.scan(tree, unused);
              }

              @Override
              public Void visitClass(ClassTree tree, Void unused) {
                spans.add(new ClassSpan(at.getStartPosition(unit, tree), at.getEndPosition(unit, tree),
                    annotationNames(trees.getElement(getCurrentPath()), new ArrayList<>())));
                return super.visitClass(tree, unused);
              }
            }.scan(top, null);
          }
        });
  }

  private static List<String> annotationNames(Element element, List<String> names) {
    for (AnnotationMirror mirror : element == null ? List.<AnnotationMirror>of() : element.getAnnotationMirrors()) {
      TypeElement type = (TypeElement) mirror.getAnnotationType().asElement();
      String name = type.getQualifiedName().toString();
      if (!name.startsWith("java.lang.annotation.") && !names.contains(name)) {
        names.add(name);
        annotationNames(type, names);
      }
    }
    return names;
  }

  private static String location(Diagnostic<? extends JavaFileObject> diagnostic) {
    return diagnostic.getSource() == null ? ""
        : sourcePath(diagnostic.getSource()) + ":" + diagnostic.getLineNumber() + ": ";
  }

  private static long endLine(
      Diagnostic<? extends JavaFileObject> diagnostic, String file, Map<String, Map<Long, Long>> ends) {
    long end = ends == null ? diagnostic.getEndPosition()
        : ends.getOrDefault(file, Map.of()).getOrDefault(diagnostic.getStartPosition(), diagnostic.getEndPosition());
    if (end == Diagnostic.NOPOS || end <= diagnostic.getStartPosition()) {
      return diagnostic.getLineNumber();
    }
    int[] starts = LINE_STARTS.computeIfAbsent(file, name -> lineStarts(diagnostic.getSource()));
    int index = Arrays.binarySearch(starts, (int) Math.min(Integer.MAX_VALUE, end - 1));
    return Math.max(diagnostic.getLineNumber(), index >= 0 ? index + 1 : -index - 1);
  }

  private static int[] lineStarts(JavaFileObject source) {
    try {
      CharSequence text = source.getCharContent(true);
      List<Integer> starts = new ArrayList<>(List.of(0));
      for (int index = 0; index < text.length(); index++) {
        if (text.charAt(index) == '\n') {
          starts.add(index + 1);
        }
      }
      return starts.stream().mapToInt(Integer::intValue).toArray();
    } catch (IOException failure) {
      return new int[] {0};
    }
  }

  private static String entry(
      Diagnostic<? extends JavaFileObject> diagnostic, Map<String, List<ClassSpan>> classes,
      Map<String, Map<Long, Long>> ends) {
    String file = sourcePath(diagnostic.getSource());
    long position = diagnostic.getPosition();
    List<String> annotations = classes.getOrDefault(file, List.of()).stream()
            .filter(span -> span.start() <= position && position < span.end())
            .sorted((left, right) -> Long.compare(right.start(), left.start()))
            .flatMap(span -> span.annotations().stream())
            .distinct().toList();
    return String.format(
        "{\"file\":%s,\"line\":%d,\"endLine\":%d,\"column\":%d,\"position\":%d,\"kind\":%s,\"message\":%s,"
            + "\"classAnnotations\":[%s]}",
        json(file), diagnostic.getLineNumber(), endLine(diagnostic, file, ends), diagnostic.getColumnNumber(), position,
        json(diagnostic.getKind().name()), json(diagnostic.getMessage(Locale.ROOT)),
        annotations.stream().map(ErrorProneReport::json).collect(Collectors.joining(",")));
  }

  private static String json(String text) {
    StringBuilder out = new StringBuilder("\"");
    for (char character : text.toCharArray()) {
      boolean quoted = character == '"' || character == '\\';
      out.append(character < 0x20 ? String.format("\\u%04x", (int) character) : quoted ? "\\" + character : character);
    }
    return out.append('"').toString();
  }
}
