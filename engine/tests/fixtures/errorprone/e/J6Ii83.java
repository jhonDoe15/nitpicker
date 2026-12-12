

import com.google.common.collect.ImmutableList;

public final class J6Ii83 {
  public void doTest() {
    ImmutableList<String> b = ImmutableList.of("foo", "bar");
    J6Ii82 client = J6Ii82.create(b.get(0), b.size() == 1 ? ImmutableList.of() : b);
  }
}
