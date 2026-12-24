package shop;

import java.util.ArrayList;
import java.util.List;

class Assigning {
  private int size;

  void setSize(int size) {
    this.size = size;
  }
}

class Pairing {
  private int size;

  void setSize(int size, int scale) {
    this.size = size;
  }
}

class Doubling {
  private int size;

  void setSize(int size) {
    this.size = size;
    this.size = size * 2;
  }
}

abstract class Declaring {
  abstract void setSize(int size);
}

class Checking {
  private int size;

  void setSize(int size) {
    if (size > 0) {
      this.size = size;
    }
  }
}

class Delegating {
  void setSize(int size) {
    keep(size);
  }

  private void keep(int size) {}
}

class Holding {
  private final List<String> names = new ArrayList<>() {};
  private final List<String> plain = new ArrayList<>();

  int size() {
    return names.size() + plain.size();
  }

  class Inner {
    private List<String> plain;

    void fill(List<String> given) {
      this.plain = given;
    }
  }
}
