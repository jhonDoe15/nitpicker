package nitpicker.structure;

final class Json {
  private static final char FIRST_PRINTABLE = ' ';

  private Json() {}

  static String quote(String text) {
    StringBuilder out = new StringBuilder("\"");
    for (int index = 0; index < text.length(); index++) {
      out.append(escape(text.charAt(index)));
    }
    return out.append('"').toString();
  }

  private static String escape(char character) {
    return switch (character) {
      case '"' -> "\\\"";
      case '\\' -> "\\\\";
      default ->
          character < FIRST_PRINTABLE
              ? String.format("\\u%04x", (int) character)
              : String.valueOf(character);
    };
  }
}
