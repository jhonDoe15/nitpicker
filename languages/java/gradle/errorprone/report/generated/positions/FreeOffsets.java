package nitpicker.errorprone.generated.positions;

import java.util.ArrayList;
import java.util.List;
import java.util.PrimitiveIterator;

public final class FreeOffsets {
  private static final String BLOCK_QUOTE = "\"\"\"";

  private FreeOffsets() {}

  public static PrimitiveIterator.OfInt of(CharSequence source) {
    String text = source.toString();
    List<Integer> free = new ArrayList<>();
    int at = 0;
    while (at < text.length()) {
      int end = afterCommentOrLiteral(text, at);
      if (end > at) {
        at = end;
        continue;
      }
      if (at > 0
          && Character.isWhitespace(text.charAt(at))
          && Character.isWhitespace(text.charAt(at - 1))) {
        free.add(at);
      }
      at++;
    }
    return free.reversed().stream().mapToInt(Integer::intValue).iterator();
  }

  private static int afterCommentOrLiteral(String text, int at) {
    if (text.startsWith("//", at)) {
      return lineEnd(text, at);
    }
    if (text.startsWith("/*", at)) {
      int end = text.indexOf("*/", at + 2);
      return end < 0 ? text.length() : end + 2;
    }
    if (text.startsWith(BLOCK_QUOTE, at)) {
      return afterQuoted(text, at + BLOCK_QUOTE.length(), BLOCK_QUOTE);
    }
    char character = text.charAt(at);
    return character == '"' || character == '\''
        ? afterQuoted(text, at + 1, String.valueOf(character))
        : at;
  }

  private static int lineEnd(String text, int at) {
    int end = at;
    while (end < text.length() && !isLineBreak(text.charAt(end))) {
      end++;
    }
    return end;
  }

  private static int afterQuoted(String text, int from, String quote) {
    int at = from;
    while (at < text.length()) {
      if (text.startsWith(quote, at)) {
        return at + quote.length();
      }
      if (quote.length() == 1 && isLineBreak(text.charAt(at))) {
        return at + 1;
      }
      at += text.charAt(at) == '\\' ? 2 : 1;
    }
    return text.length();
  }

  private static boolean isLineBreak(char character) {
    return character == '\n' || character == '\r';
  }
}
