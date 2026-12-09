package probes;

import org.mockito.Mock;

class MockScopedPatterns {
  @Mock static Runnable b;

  static void s(Object o) {
    if (o instanceof Runnable b) {
      b.run();
    }
  }
}
