package p;

import java.util.ArrayList;

class Generic {
  Object kept() {
    return lib.Keeper.keep(new ArrayList<String>());
  }
}
