package design;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.file.Path;
import java.util.List;
import java.util.Locale;
import javax.tools.Diagnostic;
import javax.tools.JavaFileObject;
import nitpicker.designfacts.ParseErrors;
import org.junit.jupiter.api.Test;

class ParseErrorsTest {
  private final ParseErrors errors = new ParseErrors(Path.of("project").toAbsolutePath());

  @Test
  void leavesOutWarnings() {
    errors.report(new Sourceless(Diagnostic.Kind.WARNING));
    assertTrue(errors.isEmpty());
  }

  @Test
  void writesAnErrorThatHasNoSourceFile() {
    errors.report(new Sourceless(Diagnostic.Kind.ERROR));
    assertEquals(List.of(":3: broken"), errors.first(5));
  }

  private record Sourceless(Diagnostic.Kind kind) implements Diagnostic<JavaFileObject> {
    @Override
    public Kind getKind() {
      return kind;
    }

    @Override
    public JavaFileObject getSource() {
      return null;
    }

    @Override
    public long getPosition() {
      return NOPOS;
    }

    @Override
    public long getStartPosition() {
      return NOPOS;
    }

    @Override
    public long getEndPosition() {
      return NOPOS;
    }

    @Override
    public long getLineNumber() {
      return 3;
    }

    @Override
    public long getColumnNumber() {
      return NOPOS;
    }

    @Override
    public String getCode() {
      return "code";
    }

    @Override
    public String getMessage(Locale locale) {
      return "broken";
    }
  }
}
