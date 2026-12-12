import com.google.errorprone.annotations.InlineMe;

public final class J6Ii84 {
  @InlineMe(replacement = "string.repeat(count)")
  public static String repeat(String string, int count) {
    return string.repeat(count);
  }
}
