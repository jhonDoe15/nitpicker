package nullarg;

import org.jspecify.annotations.NullMarked;

/** A null-marked class of the project's own: Error Prone does not trust it, so nothing is reported. */
@NullMarked
public final class Mine {
  private Mine() {}

  public static void take(String value) {}
}
