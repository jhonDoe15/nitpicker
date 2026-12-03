package shop;

import java.util.List;
import lombok.Builder;
import lombok.Getter;
import lombok.NonNull;
import lombok.Setter;
import lombok.With;

@Builder
@Getter
public class Order {
  /**
   * The id.
   * @param id is stripped by the builder setter.
   * @return is stripped by the getter.
   */
  private final long id;

  /**
   * The note.
   *
   * --- GETTER ---
   * The getter's own text.
   * @return the note
   */
  @Setter @With private final String note;

  /**
   * The lines, kept: no accessor copies a comment from a static field.
   * @return the lines
   */
  private static int lines;

  @Builder.Default private List<String> tags = new java.util.ArrayList<>();

  @Builder.Default private final int count = (1);

  public static int total(@NonNull List<Integer> values) {
    if (values == null) {
      return 0;
    }
    int sum = 0;
    for (int value : values) {
      sum += value;
    }
    return sum;
  }

  public static String first(@NonNull String a, @NonNull String b) {
    if (b == null) {
      throw new IllegalStateException();
    }
    if (b != null && a != null) {
      return a;
    }
    return b;
  }

  public static int size(@NonNull int[] values, @NonNull int primitive) {
    return values == null ? primitive : values.length;
  }
}
