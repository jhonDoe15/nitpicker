package appm;

import java.util.List;
import org.jspecify.annotations.Nullable;

public class NullableTypeArgument {
  void m(List<@Nullable String> list) {
    if (list == null) {}
  }
}
