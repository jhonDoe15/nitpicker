package corner;

record Half(int size) {
  static int count;
  static java.util.function.Supplier<Integer> later = Half::made;

  Half() {}

  static int made() {
    return 1;
  }

  int read() {
    return later.get();
  }
}

record Hollow(int size) {
  Hollow();
}

class Mixed {
  void gives() {
    return target(1);
  }

  int drops() {
    target(1);
  }

  int target(int value) {
    return value;
  }
}
