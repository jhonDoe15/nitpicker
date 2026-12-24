package nitpicker.errorprone.generated;

import com.sun.source.util.JavacTask;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Objects;
import javax.tools.Diagnostic;
import javax.tools.JavaFileObject;

public final class GeneratedCode {
  private GeneratedCode() {}

  public static Map<String, Added> record(JavacTask task, List<String> parseOptions) {
    GeneratedRecorder recorder = new GeneratedRecorder(task, parseOptions);
    task.addTaskListener(recorder);
    return recorder.generated();
  }

  public static List<Diagnostic<? extends JavaFileObject>> outside(
      List<Diagnostic<? extends JavaFileObject>> diagnostics, Map<String, Added> generated) {
    List<Diagnostic<? extends JavaFileObject>> kept = new ArrayList<>();
    for (Diagnostic<? extends JavaFileObject> diagnostic : diagnostics) {
      Added added = addedAround(diagnostic, generated);
      Long own = added.moved().get(diagnostic.getPosition());
      if (diagnostic.getMessage(Locale.ROOT).startsWith("[NullAway]")) {
        kept.add(own == null ? diagnostic : MovedDiagnostic.of(diagnostic, own));
      } else if (own == null && !added.holdsOnlyAdded(diagnostic.getPosition())) {
        kept.add(diagnostic);
      }
    }
    return kept;
  }

  private static Added addedAround(
      Diagnostic<? extends JavaFileObject> diagnostic, Map<String, Added> generated) {
    String code = Objects.requireNonNullElse(diagnostic.getCode(), "");
    return code.endsWith(".error.prone")
            && diagnostic.getSource() != null
            && SourceFiles.isFile(diagnostic.getSource())
        ? generated.getOrDefault(SourceFiles.path(diagnostic.getSource()), Added.NOTHING)
        : Added.NOTHING;
  }
}
