package plain;

public class Bare {
  static class Nested {}

  void run() {
    class Local {}
    Object anonymous = new Object() {};
  }
}
