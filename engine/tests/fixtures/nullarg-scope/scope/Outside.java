package scope;

import java.util.Optional;
import org.jspecify.annotations.Nullable;
import scope.marked.Marked;

public final class Outside {
  private Outside() {}

  public static void both(@Nullable @NonNull String value) {}

  public static <T extends Number> void bounded(T value) {}

  public static void array(@Nullable String[] values) {}

  public static void nonNullArray(@NonNull String[] values) {}

  public static void takeNonNull(@NonNull String value) {}

  public static void plain(String value) {}

  public static void useNulls() {
    both(null);
    bounded(null);
    array(null);
    nonNullArray(null);
    takeNonNull(null);
    plain(null);
    Marked.take(null);
    Optional.of(null);
  }
}
