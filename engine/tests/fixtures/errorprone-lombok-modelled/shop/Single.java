package shop;

import java.util.Objects;
import lombok.AccessLevel;
import lombok.Data;
import lombok.Getter;
import lombok.NonNull;
import lombok.Value;

@Value
public class Single {
  /**
   * The only field: the constructor Lombok writes is not a setter.
   * @param name stays.
   * @return is stripped by the getter.
   */
  String name;

  @Data
  static class Hidden {
    /**
     * No getter: toString and hashCode read the field but are not getters.
     * @return stays.
     */
    @Getter(AccessLevel.NONE)
    private String code;
  }

  static boolean empty(@NonNull String text) {
    ;
    Objects.requireNonNull(text);
    return text == null;
  }

  static String joined(@NonNull String text) {
    String out = "";
    out += Objects.requireNonNull(text);
    return text == null ? out : text;
  }

  /**
   * Lombok removes the getter annotation that comes first, and Error Prone reports nothing on the comment.
   * @param code stays.
   */
  @Getter String code;

  /**
   * Another annotation comes first: reported where the field starts.
   * @param label stays.
   */
  @Deprecated @Getter String label;
}
