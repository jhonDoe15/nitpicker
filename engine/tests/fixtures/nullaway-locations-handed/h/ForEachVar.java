package h;

import java.util.List;
import org.jspecify.annotations.Nullable;

class ForEachVar {
  void m(List<int[]> rows) {
    for (@Nullable var row : rows) {}
  }
}
