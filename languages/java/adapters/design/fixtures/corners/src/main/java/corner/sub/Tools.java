package corner.sub;

import java.util.List;

public final class Tools {
  public static final int LIMIT = 3;

  private Tools() {}

  public static int twice(int value) {
    return value * 2;
  }

  public static void shuffle(List<String> names) {
    names.clear();
  }

  public int dynamic(int value) {
    return value;
  }
}
