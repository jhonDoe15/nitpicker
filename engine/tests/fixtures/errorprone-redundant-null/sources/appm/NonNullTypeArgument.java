package appm;

import java.util.List;
import org.jspecify.annotations.NonNull;

public class NonNullTypeArgument {
  void m(List<@NonNull String> list) {
    if (list == null) {}
  }
}
