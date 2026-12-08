package p;

import java.util.ArrayList;
import java.util.List;

class Lambda {
  int size() {
    List<String> names = new ArrayList<>();
    lib.Frozen frozen = () -> names.size();
    return frozen.value();
  }
}
