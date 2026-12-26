package nitpicker.kotlinpsi.design;

import nitpicker.kotlinpsi.design.index.Index;
import nitpicker.kotlinpsi.design.model.Fun;

final class Published {
  private Published() {}

  static boolean library(Index index) {
    return index.owners.stream()
        .flatMap(owner -> owner.funs.stream())
        .noneMatch(Published::program);
  }

  private static boolean program(Fun function) {
    return "main".equals(function.name) && Entries.of(function);
  }
}
