package calls;

import static calls.Shared.*;
import static vendor.Tools.imported;

import java.io.InputStream;
import java.util.ArrayList;
import java.util.List;

public class Caller extends Middle implements First, Second {
  private static int total;
  private int size;
  private Caller next;
  private final Part part = new Part();

  public void imports() {
    help();
    imported();
  }

  public void overloads(Object value) {
    many(value);
    part.spread();
    part.spread("a");
  }

  public Object created() {
    return new First() {};
  }

  public void hides(List<String> names) {
    names.values().clear();
    Collections.sort(made());
  }

  public void localName(Sorter Collections) {
    Collections.sort(made());
  }

  public void ownValues() {
    part.values().clear();
    unknown[0] = made();
    part[0] = made();
    made()[0] = "a";
  }

  public List<String> made() {
    return new ArrayList<>();
  }

  public void readsResource(InputStream given) throws Exception {
    try (InputStream in = given) {
      in.read();
    }
    try (absent;
        this.absent) {
      given.read();
    }
  }

  public int compares(Caller other, int limit) {
    limit += other.size;
    use(other.part);
    use(other.part.kept);
    if (other != null) {
      return limit;
    }
    return other.total() + other.gone() + -other.size;
  }

  public boolean ordered(Caller other) {
    return other < 3;
  }

  public boolean same(Caller other) {
    return other == next;
  }

  int total() {
    return total;
  }

  int gone() {
    return elsewhere;
  }

  public int asks() {
    return ready() ? 1 : 2;
  }

  boolean ready() {
    return this.absent.run();
  }

  public void refuses(RuntimeException failure) {
    throw failure;
  }

  private void use(Part given) {}

  class Inside {
    void outer(String given) {
      part.spread(given);
      lost.spread(given);
    }
  }
}

class Middle {
  void many(String value) {}

  void many(Integer value) {}

  void many(Long value) {}

  void keep(String value, int count) {}
}

class Lower extends Middle {
  void keep(String value) {}
}

class Part {
  void spread(String first, String... rest) {}

  List<String> values() {
    return new ArrayList<>();
  }
}

class Sorter {
  void sort(List<String> names) {}
}

interface Origin {}

interface First extends Origin {}

interface Second extends Origin {}
