package probes;

import com.google.inject.AbstractModule;

class GuicePatternFields extends AbstractModule {
  Integer count = 0;
  Integer other = 0;

  void m(Object o) {
    if (o instanceof Integer count) {
      count = 5;
    }
    if (o instanceof Integer other) {
      System.out.println(other);
    }
  }
}
