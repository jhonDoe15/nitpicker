package gen;

import javax.annotation.processing.Generated;

@Generated("tool")
class Whole {
  boolean same(Integer a, Integer b) {
    return a == b;
  }
}

class Neighbour {
  boolean same(Integer a, Integer b) {
    return a == b;
  }

  void dead() {
    new IllegalStateException("lost");
  }
}
