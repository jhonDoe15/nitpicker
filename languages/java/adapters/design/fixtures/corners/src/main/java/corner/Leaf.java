package corner;

import static corner.sub.Tools.*;
import static corner.sub.Tools.twice;

import corner.sub.Tools;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.Objects;
import java.util.function.Function;
import java.util.function.Supplier;

public class Leaf extends Base<String> {
  private int own;
  private static int shared;
  private Leaf next;
  private Shade shade;
  private final int[] sizes = new int[4];

  public Leaf(int count) {
    super(count);
  }

  @Override
  public int measure(String given, int... sizes) {
    return sizes.length + this.sizes.length;
  }

  public int inherited(boolean plain) {
    if (plain) {
      return super.count();
    }
    return count;
  }

  public int counted() {
    return shared;
  }

  public int member() {
    return this.own;
  }

  public int foreign(Leaf other) {
    return other.own;
  }

  public void nothing(boolean stop) {
    if (stop) {
      return;
    }
    own = 1;
  }

  public int closures(Leaf other) {
    Supplier<Integer> supplier =
        () -> {
          return this.own;
        };
    Runnable run =
        new Runnable() {
          private int own;

          @Override
          public void run() {
            own = other.own;
            names().add("inner");
          }
        };
    run.run();
    return supplier.get();
  }

  public void writes(Leaf other) {
    other.own = 2;
    other.own += 3;
    other.own++;
    int seen = -other.own;
    other.next.own = seen;
    other.names().add("x");
    (other.names()).clear();
    other.names().subList(0, 1).clear();
    Collections.sort(other.names());
    Collections.sort();
    other.held().trim();
    Leaf.shared = other.count;
    Leaf.total();
    Tools.shuffle(other.names());
  }

  public void aliases(Leaf other, boolean pick) {
    List<String> kept;
    List<String> first = other.names();
    List<String> second = pick ? other.names() : names();
    List<String> unknown = missing();
    first.add("a");
    first.remove("a");
    second.add("b");
    unknown.add("c");
    (pick ? other.names() : names()).clear();
    kept = first;
    kept.add("d");
    names().get(0);
  }

  public void passes(Leaf other, int value) {
    measure("a", value, value);
    measure(other.held());
    new Holder(other);
    new Holder(other, value);
    unresolved(other);
    twice(value);
    corner.sub.Tools.twice(value);
    Tools.twice(value);
    new Tools().dynamic(value);
    Tools.dynamic(value);
    Leaf.this.member();
    this.next.member();
    (this).member();
    super.count();
    boolean same = other == this || this != other;
    boolean more = value + other.own > 0;
    if (other instanceof Leaf leaf && leaf.own > 0) {
      leaf.member();
    }
    synchronized (other) {
      own = value;
    }
  }

  public int types(Object given, Leaf other) {
    var made = new Leaf(1);
    var text = "text";
    var number = 5;
    var cast = (Leaf) given;
    var picked = number > 1 ? made : cast;
    var mixed = number > 1 ? made : text;
    var self = this;
    var length = sizes.length;
    var tint = Shade.DARK;
    var assigned = (other.next = made);
    var none = other.names().size();
    var lost = other.lost;
    var limit = Tools.LIMIT;
    java.util.List<? extends Leaf> wide = new ArrayList<Leaf>();
    @Deprecated Leaf marked = other;
    for (var item : wide) {
      item.member();
    }
    return made.own + picked.own + self.own + assigned.member() + cast.member() + marked.member();
  }

  public void references(Leaf other) {
    Function<Leaf, Integer> unbound = Leaf::member;
    Supplier<Integer> bound = (other::member);
    Supplier<Integer> parent = super::count;
    Function<Integer, Leaf> maker = Leaf::new;
    Shape shape = Leaf::area;
    Shape changed;
    changed = Leaf::area;
    use(Leaf::area, 1);
    use((Shape) Leaf::area, 2);
    Holder held = new Holder(Leaf::area);
    Wide wide = Leaf::area;
    Object any = (Runnable) this::close;
  }

  public Shape returned() {
    return Leaf::area;
  }

  private static int area(int side) {
    return side * side;
  }

  private static int area(int width, int height) {
    return width * height;
  }

  private void use(Shape shape, int times) {
    shape.area(times);
  }

  public int decisions(Shade tint, String word, int size) {
    if (tint == Shade.DARK) {
      return 1;
    } else if (tint == Shade.LIGHT || Shade.MIDDLE == tint) {
      return 2;
    }
    if (word.equals("a")) {
      return 3;
    } else if (Objects.equals(word, "b")) {
      return 4;
    } else if (Strings.equals(word, "c", true)) {
      return 5;
    } else if (word == null) {
      return 6;
    }
    if (size == -1 || size == 0) {
      return 7;
    } else if (size == LIMIT) {
      return 8;
    }
    boolean both = tint == Shade.DARK || tint == Shade.LIGHT;
    boolean split = tint == Shade.DARK || size == 2;
    return switch (tint) {
      case DARK, LIGHT -> 9;
      case MIDDLE -> 10;
      default -> 11;
    };
  }

  public String patterns(Object given) {
    switch (given) {
      case String text when text.isEmpty():
        return "empty";
      case Leaf leaf:
        return leaf.held();
      case null:
      default:
        break;
    }
    int step = 0;
    do {
      step++;
    } while (step < own);
    for (; ; ) {
      if (step > 2) {
        break;
      }
      step++;
    }
    try (Leaf opened = new Leaf(1);
        Tools odd = null) {
      opened.member();
    } catch (RuntimeException failed) {
      throw failed;
    } finally {
      close();
    }
    return null;
  }

  public int redeclared(boolean pick) {
    if (pick) {
      int value = 1;
      own = value;
    }
    for (int value = 0; value < 2; value++) {
      own += value;
    }
    Runnable nested =
        () -> {
          int value = 3;
          own = value;
        };
    return own;
  }

  public Leaf chain() {
    return this.next.next.next;
  }

  public int branches(boolean one, Leaf other) {
    int kept = one ? other.member() : other.foreign(this);
    if (!one) {
      other.nothing(one);
    } else {
      other.member();
    }
    return kept;
  }

  static final class Holder {
    private final Leaf leaf;

    Holder(Leaf leaf) {
      this.leaf = leaf;
    }

    Holder(Leaf leaf, int size) {
      this.leaf = leaf;
    }

    Holder(Shape shape) {
      this.leaf = null;
    }

    Leaf leaf() {
      return (this.leaf);
    }

    int through() {
      return leaf().member();
    }

    void through(int value) {
      leaf().next.member();
    }

    boolean same(Holder other) {
      return leaf.equals(other.leaf);
    }
  }
}
