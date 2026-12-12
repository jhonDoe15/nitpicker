

import com.google.errorprone.annotations.InlineMe;
import java.util.ArrayList;
import java.util.List;

public final class J6Ii15 {
  @Deprecated
  @InlineMe(
      replacement = "new ArrayList<V>()",
      imports = {"java.util.ArrayList"})
  public static <K, V> List<V> create() {
    return new ArrayList<V>();
  }
}
