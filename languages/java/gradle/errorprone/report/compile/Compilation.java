package nitpicker.errorprone.compile;

import com.sun.source.util.JavacTask;
import java.io.IOException;
import java.nio.charset.Charset;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import javax.tools.Diagnostic;
import javax.tools.DiagnosticCollector;
import javax.tools.JavaCompiler;
import javax.tools.JavaFileObject;
import javax.tools.StandardJavaFileManager;
import javax.tools.ToolProvider;
import nitpicker.errorprone.arguments.JavacOptions;
import nitpicker.errorprone.flags.CrashSite;
import nitpicker.errorprone.generated.Added;
import nitpicker.errorprone.generated.GeneratedCode;
import nitpicker.errorprone.generated.SourceFiles;
import nitpicker.errorprone.sources.LombokConfig;

record Compilation(Outcome outcome, boolean compiled) {
  private static final String FOUND = ".error.prone";
  private static final String CRASHED = ".error.prone.crash";
  private static final Pattern CHECK = Pattern.compile("BugPattern: (\\w+)");

  static Compilation of(List<String> options, List<String> sources) throws IOException {
    JavaCompiler compiler = ToolProvider.getSystemJavaCompiler();
    DiagnosticCollector<JavaFileObject> collected = new DiagnosticCollector<>();
    Charset charset = options.contains("-encoding") ? null : StandardCharsets.UTF_8;
    try (StandardJavaFileManager files =
        compiler.getStandardFileManager(collected, Locale.ROOT, charset)) {
      var units = files.getJavaFileObjectsFromStrings(sources);
      JavacTask task = (JavacTask) compiler.getTask(null, files, collected, options, null, units);
      SourceNotes notes = new SourceNotes(options.getLast().contains("-XepPatchChecks:"));
      ClassRecorder.record(task, notes);
      Map<String, Added> generated =
          LombokConfig.onPath(options)
              ? GeneratedCode.record(task, JavacOptions.parseOptions(options))
              : Map.of();
      boolean compiled = task.call();
      return new Compilation(
          outcome(GeneratedCode.outside(collected.getDiagnostics(), generated), notes), compiled);
    }
  }

  Outcome outcomeOf(Path argumentsFile) {
    if (compiled || !outcome.errors().isEmpty()) {
      return outcome;
    }
    String error = "javac failed on " + argumentsFile + " without reporting an error";
    return new Outcome(outcome.entries(), List.of(error), outcome.crashes());
  }

  Compilation withCrashes(Map<CrashSite, String> crashes) {
    return new Compilation(new Outcome(outcome.entries(), outcome.errors(), crashes), compiled);
  }

  static Outcome outcome(
      List<Diagnostic<? extends JavaFileObject>> diagnostics, SourceNotes notes) {
    Outcome outcome = new Outcome(new ArrayList<>(), new ArrayList<>(), new LinkedHashMap<>());
    for (Diagnostic<? extends JavaFileObject> diagnostic : diagnostics) {
      Matcher check = CHECK.matcher(diagnostic.getMessage(Locale.ROOT));
      if (endsWith(diagnostic, FOUND) && SourceFiles.isFile(diagnostic.getSource())) {
        outcome.entries().add(Entries.of(diagnostic, notes));
      } else if (endsWith(diagnostic, CRASHED) && check.find()) {
        String file = diagnostic.getSource().toUri().getPath();
        outcome
            .crashes()
            .putIfAbsent(
                new CrashSite(check.group(1), file), Entries.crash(diagnostic, check.group(1)));
      } else if (diagnostic.getKind() == Diagnostic.Kind.ERROR) {
        outcome.errors().add(Entries.error(diagnostic));
      }
    }
    return outcome;
  }

  private static boolean endsWith(Diagnostic<?> diagnostic, String code) {
    return diagnostic.getSource() != null
        && diagnostic.getCode() != null
        && diagnostic.getCode().endsWith(code);
  }
}
