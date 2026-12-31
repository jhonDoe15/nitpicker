package leaked;

class Leaked {
  static int count;
  final Object lock = new Object();

  void first() {
    synchronized (Leaked.class) {
      count = 4;
    }
  }

  void second() {
    synchronized (lock) {
      count = 1;
    }
  }
}

class Kept {
  static int count;
  final Object lock = new Object();

  void only() {
    synchronized (lock) {
      count = 1;
    }
  }
}
