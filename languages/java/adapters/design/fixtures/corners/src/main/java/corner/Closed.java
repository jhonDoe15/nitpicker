package corner;

import static corner.sub.Tools.absent;
import static corner.sub.Tools.dynamic;
import static corner.sub.Tools.twice;

import corner.sub.Tools;
import java.util.function.Supplier;

public class Closed {
  private int size;
  private static int shared;
  private Closed next;
  private final Rich rich = new Rich();
  private final Loner loner = new Loner();

  public void nothing() {
    return;
  }

  public int size() {
    return size;
  }

  public int viaCall() {
    return size();
  }

  public int sharedSize() {
    return this.shared;
  }

  public void imports(int value) {
    absent(value);
    dynamic(value);
    twice(value);
    elsewhere(value);
  }

  static void all(int times, Closed... given) {}

  static void one(Closed given) {}

  static void shapes(int times, Shape... shapes) {}

  static void shape(Shape shape) {}

  public void passes(Closed other) {
    all(1, other, other);
    one(other);
    one(other, other);
    absent(other);
    other.new Inner();
    shapes(1, Closed::area);
    shape(Closed::area);
    shape(1, Closed::area);
    absent(Closed::area);
    shapes(1, null, Closed::area);
    Object maker = Closed::new;
    Supplier<Rich> empty = Rich::new;
    Object any = Rich::new;
    var span = other.length;
    var later;
    Shape made = Rich::new;
  }

  static int area(int side) {
    return side;
  }

  static int area(int side, int other) {
    return side + other;
  }

  public int asks(Closed other) {
    if (other.rich.run() > 0) {
      return other.length;
    } else if (other.loner.run() > 0) {
      return super.missing.length;
    }
    return super.hashCode();
  }

  public void clears(Bag bag) {
    bag.clear();
    bag.bag().clear();
  }

  public void nested(Closed other) {
    int size = 1;
    Object inner =
        new Object() {
          int count() {
            int size = 2;
            this.count();
            super.toString();
            Closed.this.size();
            other.next.size();
            other.size();
            return size() + size;
          }
        };
  }

  public boolean words(String word) {
    if (Strings.equals(word, "c")) {
      return true;
    } else if (this == word) {
      return false;
    }
    return word.equals("d");
  }

  public void closes() {
    try (Closed self = this) {
      size = 1;
    }
  }

  @Mark
  public void marked() {}

  public int main() {
    return 1;
  }

  public void main(String[] args) {}

  public static int main(Integer count) {
    return count;
  }

  @interface Mark {}

  class Inner {
    Inner() {}
  }
}

class Bag {
  private int filled;

  void clear() {
    filled = filled - 1;
  }

  Bag bag() {
    return this;
  }
}

@lombok.Data
class Rich {
  private int size;

  Rich() {}

  Rich(int size) {
    this.size = size;
  }

  int run() {
    return size + 1;
  }
}

class Loner {
  static boolean equals(Loner other) {
    return other == null;
  }

  int run() {
    return 2;
  }
}

class Parent {
  static int shared(int value) {
    return value;
  }

  <E> int take(E item) {
    return 1;
  }

  int keep(String item) {
    return 1;
  }
}

class Child extends Parent {
  int shared(int value) {
    return value;
  }

  int take(String item) {
    return 2;
  }

  int keep(int item) {
    return 2;
  }
}

class Heir extends Child {
  Heir() {
    super();
  }

  int inherited() {
    return super.shared(1) + super.take("a");
  }
}
