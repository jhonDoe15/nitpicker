package probes;

import com.google.inject.AbstractModule;

class GuiceScopedPatterns extends AbstractModule {
  Integer count = 0;
  String name = "";

  void m(Object o) {
    if (o instanceof Integer count) {
      count = 5;
      System.out.println(count);
    }
    if (o instanceof String name && name.isEmpty()) {
      System.out.println(name);
    }
  }
}
