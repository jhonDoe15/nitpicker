package nitpicker.errorprone.generated;

import java.io.IOException;
import java.io.UncheckedIOException;
import java.util.Locale;
import javax.tools.Diagnostic;
import javax.tools.JavaFileObject;

public record MovedDiagnostic(
    Diagnostic<? extends JavaFileObject> diagnostic, long at, long line, long column)
    implements Diagnostic<JavaFileObject> {
  private static final int TAB_WIDTH = 8;

  public static Diagnostic<JavaFileObject> of(
      Diagnostic<? extends JavaFileObject> diagnostic, long at) {
    try {
      CharSequence text = diagnostic.getSource().getCharContent(true);
      String before = text.subSequence(0, (int) Math.min(at, text.length())).toString();
      String rest = text.subSequence(before.length(), text.length()).toString();
      String lines = before.replace("\r\n", "\n");
      boolean insideLineBreak = lines.endsWith("\r") && rest.startsWith("\n");
      String shown = insideLineBreak ? lines.substring(0, lines.length() - 1) : lines;
      return new MovedDiagnostic(diagnostic, at, lineOf(shown), columnOf(shown));
    } catch (IOException unreadable) {
      throw new UncheckedIOException(unreadable);
    }
  }

  private static int lineStart(String before) {
    return Math.max(before.lastIndexOf('\n'), before.lastIndexOf('\r')) + 1;
  }

  private static long lineOf(String before) {
    return before.chars().filter(character -> character == '\n' || character == '\r').count() + 1;
  }

  private static long columnOf(String before) {
    long column = 0;
    for (int index = lineStart(before); index < before.length(); index++) {
      column += before.charAt(index) == '\t' ? TAB_WIDTH - column % TAB_WIDTH : 1;
    }
    return column + 1;
  }

  @Override
  public Kind getKind() {
    return diagnostic.getKind();
  }

  @Override
  public JavaFileObject getSource() {
    return diagnostic.getSource();
  }

  @Override
  public long getPosition() {
    return at;
  }

  @Override
  public long getStartPosition() {
    return at;
  }

  @Override
  public long getEndPosition() {
    return at;
  }

  @Override
  public long getLineNumber() {
    return line;
  }

  @Override
  public long getColumnNumber() {
    return column;
  }

  @Override
  public String getCode() {
    return diagnostic.getCode();
  }

  @Override
  public String getMessage(Locale locale) {
    return diagnostic.getMessage(locale);
  }
}
