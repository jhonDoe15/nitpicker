package p;

import java.util.ArrayList;
import java.util.List;

class Plain {
  private final List<String> names = new ArrayList<>();

  int count() {
    Runnable run = () -> names.add("x");
    run.run();
    return lib.Keeper.pass(names).hashCode();
  }
}
