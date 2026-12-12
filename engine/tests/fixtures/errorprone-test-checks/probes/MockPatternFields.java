package probes;

import org.mockito.Mock;

class MockPatternFields {
  @Mock static Runnable a;
  @Mock static Runnable b;

  void m(Object o) {
    if (o instanceof Runnable a) {
      a.run();
    }
  }

  static void s(Object o) {
    if (o instanceof Runnable b) {
      b.run();
    }
  }
}
