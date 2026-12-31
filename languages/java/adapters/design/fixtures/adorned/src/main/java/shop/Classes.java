package shop;

class Guarded {
  synchronized int run() {
    return 1;
  }
}

class Tagged {
  int run(@Named String name) {
    return 1;
  }
}

class Made {
  private final Object lock = Maker.make();

  int run() {
    return 1;
  }
}

class Copied {
  private final String text;
  private final int size = 1;

  Copied(String text) {
    this.text = text;
  }

  int run() {
    return size + 1;
  }
}

class Counting {
  private int size;

  Counting() {
    size++;
  }

  int run() {
    return size + 1;
  }
}

class Branching {
  private int size;

  Branching(int size) {
    if (size > 0) {
      this.size = size;
    }
  }

  int run() {
    return size + 1;
  }
}

class Calling {
  Calling() {
    Maker.make().toString();
  }

  int run() {
    return 1;
  }
}

class Unwritten {
  Unwritten() {}

  int run() {
    return 1;
  }
}

class Maker {
  static Object make() {
    return new Object();
  }

  static void main(String name) {}

  public static void main() {}

  public static void main(String[] args, int count) {}
}
