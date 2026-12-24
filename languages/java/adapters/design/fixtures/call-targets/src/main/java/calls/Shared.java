package calls;

import java.util.ArrayList;
import java.util.List;

public final class Shared {
  private Shared() {}

  public static void help() {}
}

class FieldNamed {
  private Sorter Collections;

  void sorts() {
    Collections.sort(made());
  }

  List<String> made() {
    return new ArrayList<>();
  }
}

class TypeNamed {
  void sorts() {
    Collections.sort(made());
  }

  List<String> made() {
    return new ArrayList<>();
  }

  static class Collections {
    static void sort(List<String> names) {}
  }
}
