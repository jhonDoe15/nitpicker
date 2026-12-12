class Res {
  static AutoCloseable open() { return null; }
  static String compute() { return ""; }
  void run() throws Exception {
    try (AutoCloseable ctx = open()) {
      work();
    }
    try (var swap = open(); AutoCloseable other = open()) {
      work();
    }
    String leftover = compute();
    int alsoUnused = 1;
  }
  void work() {}
}
