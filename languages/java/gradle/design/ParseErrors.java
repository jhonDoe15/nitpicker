package nitpicker.designfacts;

import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import javax.tools.Diagnostic;
import javax.tools.DiagnosticListener;
import javax.tools.FileObject;
import javax.tools.JavaFileObject;

public final class ParseErrors implements DiagnosticListener<JavaFileObject> {
  private final Path root;
  private final List<String> written = new ArrayList<>();

  public ParseErrors(Path root) {
    this.root = root;
  }

  @Override
  public void report(Diagnostic<? extends JavaFileObject> diagnostic) {
    if (diagnostic.getKind() == Diagnostic.Kind.ERROR) {
      written.add(describe(diagnostic));
    }
  }

  private String describe(Diagnostic<? extends JavaFileObject> diagnostic) {
    JavaFileObject source = diagnostic.getSource();
    String where = source == null ? "" : relative(root, source);
    return where + ":" + diagnostic.getLineNumber() + ": " + diagnostic.getMessage(Locale.ROOT);
  }

  public boolean isEmpty() {
    return written.isEmpty();
  }

  public List<String> first(int limit) {
    return written.stream().limit(limit).toList();
  }

  public static String relative(Path root, FileObject file) {
    return root.relativize(Path.of(file.toUri())).toString().replace('\\', '/');
  }
}
