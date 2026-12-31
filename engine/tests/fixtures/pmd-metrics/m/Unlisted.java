package m;

import java.util.concurrent.Callable;

class Unlisted {
  int nested(int x) {
    return switch (switch (x) { case 1 -> 2; default -> 3; }) {
      case 2 -> 5;
      default -> 6;
    };
  }

  static class Base {
    void run() {}
  }

  class Derived extends Base {
    void run() {
      Derived.super.run();
    }
  }

  void task(Callable<?> task) {
    task(() -> { throw new Exception(); });
  }

  void task(Runnable task) {
    task(() -> { while (true); });
    task(() -> {});
  }
}
