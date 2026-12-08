package gen;

import java.util.List;
import javax.annotation.processing.Generated;

class Members {
  @Generated("tool")
  boolean method(Integer a, Integer b) {
    return a == b;
  }

  @Generated(value = "tool", date = "today")
  boolean field = Integer.valueOf(1000) == Integer.valueOf(1000);

  boolean plain = Integer.valueOf(2000) == Integer.valueOf(2000);

  @Generated({})
  boolean empty(Integer a, Integer b) {
    return a == b;
  }

  @Generated(value = {}, comments = "none")
  boolean emptyValue(Integer a, Integer b) {
    return a == b;
  }

  @javax.annotation.processing.Generated(value = {"x", "y"})
  boolean qualified(Integer a, Integer b) {
    return a == b;
  }

  boolean local(Integer a, Integer b) {
    @Generated("tool") boolean inner = a == b;
    boolean outer = a == b;
    return inner && outer;
  }

  boolean parameter(@Generated("tool") Integer a, Integer b) {
    return a == b;
  }

  int loop(List<Integer> names, Integer b) {
    int count = 0;
    for (@Generated("tool") Integer name : names) {
      if (name == b) {
        count++;
      }
    }
    return count;
  }

  void dead() {
    new IllegalStateException("kept");
  }

  @Generated("tool")
  void deadGenerated() {
    new IllegalStateException("kept at error level");
  }

  @Generated("tool")
  static class Nested {
    boolean same(Integer a, Integer b) {
      return a == b;
    }

    class Deeper {
      boolean same(Integer a, Integer b) {
        return a == b;
      }
    }
  }

  class Open {
    boolean same(Integer a, Integer b) {
      return a == b;
    }
  }
}
