package fp;

import lombok.Getter;
import lombok.Setter;

@Getter
@Setter
public class JobProperties {
  /**
   * Options for the {@link String} polling and {@code the rest}.
   */
  private String jobs = "";

  /**
   * A comment that stays malformed, with {@code an open brace.
   */
  private String broken = "";
}

class Plain {
  /**
   * Written without accessors: {@link String} and {@code ok} are fine.
   */
  String fine = "";

  /**
   * Written without accessors and malformed: {@code oops.
   */
  String bad = "";
}
