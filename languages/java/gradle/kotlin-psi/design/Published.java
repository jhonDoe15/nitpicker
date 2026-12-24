package nitpicker.kotlinpsi.design;

import nitpicker.kotlinpsi.design.model.Fun;
import nitpicker.kotlinpsi.design.model.Owner;
import nitpicker.kotlinpsi.design.index.Index;

public final class Published {
  private Published() {}

  public static boolean library(Index index) {
    for (Owner owner : index.owners) {
      if (hasMain(owner)) {
        return false;
      }
    }
    return true;
  }

  private static boolean hasMain(Owner owner) {
    for (Fun function : owner.funs) {
      if (function.name.equals("main") && Entries.of(function)) {
        return true;
      }
    }
    return false;
  }
}
