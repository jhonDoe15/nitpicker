package corner;

import java.util.Date;
import java.util.HashMap;
import java.util.Map;
import java.util.function.Supplier;

interface Shape {
  int EDGE = 1;

  int area(int side);

  static Shape unit() {
    return side -> side;
  }

  default int doubled(int side) {
    return area(side) * 2;
  }
}

interface Wide extends Shape {
  int other(int one, int two);

  class Inner {
    public int deep() {
      return EDGE;
    }
  }
}

interface Outside extends Runnable {
  void more();
}

@interface Marker {
  String value() default "";
}

enum Shade {
  DARK,
  LIGHT {
    @Override
    int weight() {
      return 2;
    }
  },
  MIDDLE;

  static final Shade FALLBACK = DARK;
  private final Date made = new Date();
  static final Object OTHER = new Object();
  int[] parts = new int[] {1};

  int weight() {
    return 1;
  }
}

record Point(int across, int down) {
  static final int ORIGIN = 0;

  Point {
    if (across < 0) {
      throw new IllegalArgumentException("across");
    }
  }

  Point() {
    this(0, 0);
  }

  Point(int both) {
    this(both, both);
  }

  public int across() {
    return across;
  }

  public int down(int extra) {
    return down + extra;
  }
}

record Blank() {
  Blank {}
}

record Pair(String left, String right) {
  Pair {}
}

class Setter {
  private int value;
  private static int count;
  private Date when;
  private Map<String, String> table = new HashMap<>();
  private Supplier<Integer> later = this::getValue;
  private final Supplier<Integer> fixed = this::getValue;
  private final Supplier<Integer> given;

  Setter(Supplier<Integer> given) {
    this.given = given;
  }

  public int getValue() {
    return value;
  }

  public int getCount() {
    return count;
  }

  public int missing() {
    return Elsewhere.value;
  }

  public void setValue(int value) {
    this.value = value;
  }

  public void setBoth(int value, int other) {
    this.value = value + other;
  }

  public void setTwice(int value) {
    this.value = value;
    this.value = value;
  }

  public void setLater(int value) {
    setValue(value);
  }

  public void setWhen() {
    when = new Date();
    this.table = new HashMap<>();
  }

  public void setIf(int value) {
    if (value > 0) {
      this.value = value;
    }
  }

  public Integer read() {
    return later.get() + fixed.get() + given.get();
  }

  @Override
  public String toString() {
    return "setter";
  }

  @Override
  public boolean equals(Object other) {
    return other == this;
  }

  public String toString(int width) {
    return "wide";
  }

  synchronized native void setNative(int value);

  private class Shadow {
    private Date when;

    void fill(Date table) {
      when = new Date();
      table = new Date();
      Setter.this.when = new Date();
    }
  }
}

class Plain {
  private String text;

  Plain(String text) {
    super();
    this.text = text;
  }

  Plain() {
    this("");
  }

  int run() {
    return 1;
  }
}

class Wrapped {
  private String text;

  Wrapped(String text) {
    super();
    this.text = text;
  }

  int run() {
    return 1;
  }
}

class Restarted {
  private String text;

  Restarted() {
    this();
  }

  int run() {
    return 1;
  }
}

class Eager {
  private String text;

  Eager(String text) {
    this.text = text.trim();
  }
}

class Checked {
  private String text;

  Checked(@Deprecated String text) {
    if (text == null) {
      throw new IllegalArgumentException();
    }
    this.text = text;
  }
}

class Extended extends Plain {
  Extended() {
    super("a");
  }

  void forward(int value) {
    target(value, 1, missing);
  }

  int forwardBack(int value) {
    return target(value, value, 2);
  }

  int plain() {
    return 3;
  }

  void assigned(int value) {
    value = 2;
  }

  int target(int one, int two, int three) {
    return one + two + three;
  }
}
