package u;

import lib5.Derived;
import lib5.Sub;

class Below {
  void m(Sub<?, Derived<?>> s, Sub<?, ?> s2, Sub<String, Derived<String>> s3) {
    s.field = null;
    s.assign(null);
    s2.assign(null);
    s3.assign(null);
  }
}
