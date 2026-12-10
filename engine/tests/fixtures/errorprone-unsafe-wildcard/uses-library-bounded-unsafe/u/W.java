package u;

import lib5.Base;
import lib5.Gen;
import lib5.Wild;

class W {
  void m(Base<?> b) {
    Wild.take(null, b);
    Wild.<Base<?>>take(null, null);
    Gen<?> g = Wild.give(b);
  }
}
