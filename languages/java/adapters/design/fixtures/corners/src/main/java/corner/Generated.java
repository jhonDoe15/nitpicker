package corner;

import lombok.Getter;

class Generated {
  @Getter
  static class Grounded {
    int size;
  }

  interface Taking extends Grounded {
    void on(int value);
  }

  static void one(int left) {}

  static void one(int left, int right) {}

  void use() {
    Taking taking = Generated::one;
  }
}
