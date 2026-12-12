package u;

import lib5.RawBound;

@SuppressWarnings("rawtypes")
class RawClass {
  void m(RawBound<Enum> k) {
    k.hold(null);
    k.held = null;
  }
}
