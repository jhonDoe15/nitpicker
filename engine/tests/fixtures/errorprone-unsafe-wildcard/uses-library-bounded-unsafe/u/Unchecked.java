package u;

import lib5.Raw;

@SuppressWarnings({"rawtypes", "unchecked"})
class Unchecked {
  void m(Enum raw) {
    Raw.take(null, raw);
    Object o = Raw.give(raw);
  }
}
