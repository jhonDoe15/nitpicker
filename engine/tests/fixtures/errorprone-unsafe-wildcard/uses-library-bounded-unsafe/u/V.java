package u;

import lib5.Base;
import lib5.K;

class V {
  void m(K<?, Base<?>> k, K<?, ?> k2) {
    k.f = null;
    k.set(null);
    k2.set(null);
  }
}
