package nitpicker.errorprone.compile;

import java.util.Locale;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.stream.Collectors;
import javax.tools.Diagnostic;
import javax.tools.JavaFileObject;
import nitpicker.errorprone.generated.SourceFiles;

final class Entries {
  private static final char FIRST_PRINTABLE = ' ';
  private static final Pattern CAUSE = Pattern.compile("Stack Trace:\\s*+(.+)");

  private Entries() {}

  static String of(Diagnostic<? extends JavaFileObject> diagnostic, SourceNotes notes) {
    String file = SourceFiles.path(diagnostic.getSource());
    long position = diagnostic.getPosition();
    return String.format(
        Locale.ROOT,
        "{\"file\":%s,\"line\":%d,\"endLine\":%d,\"column\":%d,\"position\":%d,\"kind\":%s,"
            + "\"message\":%s,\"classAnnotations\":[%s]}",
        json(file),
        diagnostic.getLineNumber(),
        endLine(diagnostic, notes),
        diagnostic.getColumnNumber(),
        position,
        json(diagnostic.getKind().name()),
        json(diagnostic.getMessage(Locale.ROOT)),
        notes.annotationsAt(file, position).stream()
            .map(Entries::json)
            .collect(Collectors.joining(",")));
  }

  static String crash(Diagnostic<? extends JavaFileObject> diagnostic, String check) {
    Matcher cause = CAUSE.matcher(diagnostic.getMessage(Locale.ROOT));
    return "{\"crash\":"
        + json(check)
        + ",\"cause\":"
        + json(cause.find() ? cause.group(1).strip() : "")
        + ","
        + of(diagnostic, new SourceNotes(false)).substring(1);
  }

  static String error(Diagnostic<? extends JavaFileObject> diagnostic) {
    String message = diagnostic.getMessage(Locale.ROOT);
    return diagnostic.getSource() == null
        ? message
        : SourceFiles.path(diagnostic.getSource())
            + ":"
            + diagnostic.getLineNumber()
            + ": "
            + message;
  }

  private static long endLine(Diagnostic<? extends JavaFileObject> diagnostic, SourceNotes notes) {
    long end = notes.endOf(SourceFiles.path(diagnostic.getSource()), diagnostic);
    if (end == Diagnostic.NOPOS || end <= diagnostic.getStartPosition()) {
      return diagnostic.getLineNumber();
    }
    return Math.max(diagnostic.getLineNumber(), notes.lineAt(diagnostic.getSource(), end - 1));
  }

  private static String json(String text) {
    return text.chars().mapToObj(Entries::escaped).collect(Collectors.joining("", "\"", "\""));
  }

  private static String escaped(int character) {
    if (character < FIRST_PRINTABLE) {
      return String.format(Locale.ROOT, "\\u%04x", character);
    }
    String text = Character.toString(character);
    return character == '"' || character == '\\' ? "\\" + text : text;
  }
}
