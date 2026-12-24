package nitpicker.errorprone;

import com.sun.source.tree.CompilationUnitTree;
import com.sun.source.util.JavacTask;
import java.io.IOException;
import java.net.URI;
import java.util.List;
import java.util.Locale;
import javax.tools.Diagnostic;
import javax.tools.JavaCompiler;
import javax.tools.JavaFileObject;
import javax.tools.SimpleJavaFileObject;
import javax.tools.ToolProvider;

public final class Parsed {
  private Parsed() {}

  public static JavaFileObject source(String uri, String text) {
    return new SimpleJavaFileObject(URI.create(uri), JavaFileObject.Kind.SOURCE) {
      @Override
      public CharSequence getCharContent(boolean ignoreEncodingErrors) {
        return text;
      }
    };
  }

  public static JavacTask task(List<String> options, JavaFileObject... sources) {
    JavaCompiler compiler = ToolProvider.getSystemJavaCompiler();
    return (JavacTask) compiler.getTask(null, null, problem -> {}, options, null, List.of(sources));
  }

  public static CompilationUnitTree unit(String text) throws IOException {
    return task(List.of(), source("file:///A.java", text)).parse().iterator().next();
  }

  public record Found(
      JavaFileObject source, String code, String message, Kind kind, long start, long end)
      implements Diagnostic<JavaFileObject> {
    public static Found warning(JavaFileObject source, String message, long start, long end) {
      return new Found(source, "compiler.warn.error.prone", message, Kind.WARNING, start, end);
    }

    public static Found warning(JavaFileObject source, String message, long at) {
      return warning(source, message, at, at);
    }

    @Override
    public Kind getKind() {
      return kind;
    }

    @Override
    public JavaFileObject getSource() {
      return source;
    }

    @Override
    public long getPosition() {
      return start;
    }

    @Override
    public long getStartPosition() {
      return start;
    }

    @Override
    public long getEndPosition() {
      return end;
    }

    @Override
    public long getLineNumber() {
      return 1;
    }

    @Override
    public long getColumnNumber() {
      return start + 1;
    }

    @Override
    public String getCode() {
      return code;
    }

    @Override
    public String getMessage(Locale locale) {
      return message;
    }
  }
}
