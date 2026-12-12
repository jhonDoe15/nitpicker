package tu;

import java.util.function.Function;
import tu.marks.Tag;

public enum Escapes {
  TAB;

  private final @Tag("a\tb") Function<String, String> escaped = null;
}
