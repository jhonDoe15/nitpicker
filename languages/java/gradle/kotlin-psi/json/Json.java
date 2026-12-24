package nitpicker.kotlinpsi.json;

import java.util.Collection;
import java.util.Map;
import nitpicker.kotlinpsi.syntax.Nullable;

public final class Json {
  private static final char FIRST_PRINTABLE = ' ';

  private Json() {}

  public record Raw(String text) {}

  public static String of(Object value) {
    StringBuilder out = new StringBuilder();
    write(out, value);
    return out.toString();
  }

  public static String quote(String text) {
    StringBuilder out = new StringBuilder();
    appendQuoted(out, text);
    return out.toString();
  }

  private static void write(StringBuilder out, @Nullable Object value) {
    if (value instanceof Raw raw) {
      out.append(raw.text());
    } else if (value instanceof Map<?, ?> map) {
      writeMap(out, map);
    } else if (value instanceof Collection<?> collection) {
      writeList(out, collection);
    } else if (value == null || value instanceof Number || value instanceof Boolean) {
      out.append(value);
    } else {
      appendQuoted(out, value.toString());
    }
  }

  private static void writeMap(StringBuilder out, Map<?, ?> map) {
    out.append('{');
    boolean first = true;
    for (Map.Entry<?, ?> entry : map.entrySet()) {
      if (entry.getValue() != null) {
        out.append(first ? "" : ",");
        first = false;
        appendQuoted(out, String.valueOf(entry.getKey()));
        out.append(':');
        write(out, entry.getValue());
      }
    }
    out.append('}');
  }

  private static void writeList(StringBuilder out, Collection<?> collection) {
    out.append('[');
    boolean first = true;
    for (Object item : collection) {
      out.append(first ? "" : ",");
      first = false;
      write(out, item);
    }
    out.append(']');
  }

  private static void appendQuoted(StringBuilder out, String text) {
    out.append('"');
    for (int index = 0; index < text.length(); index++) {
      out.append(escape(text.charAt(index)));
    }
    out.append('"');
  }

  private static String escape(char c) {
    return switch (c) {
      case '"' -> "\\\"";
      case '\\' -> "\\\\";
      case '\n' -> "\\n";
      case '\r' -> "\\r";
      case '\t' -> "\\t";
      default -> c < FIRST_PRINTABLE ? String.format("\\u%04x", (int) c) : String.valueOf(c);
    };
  }
}
