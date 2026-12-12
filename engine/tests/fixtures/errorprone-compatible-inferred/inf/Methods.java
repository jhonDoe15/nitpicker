package inf;

import com.google.errorprone.annotations.CompatibleWith;
import java.io.IOException;
import java.util.List;

class Methods {
  <M> void one(@CompatibleWith("M") Object value, M other) {}

  <M> void two(M first, @CompatibleWith("M") Object value, M second) {}

  static <M> void both(@CompatibleWith("M") Object value, List<M> list) {}

  <M extends Number> void bounded(@CompatibleWith("M") Object value, M other) {}

  <M> M returned(@CompatibleWith("M") Object value) {
    return null;
  }

  <M> void unused(@CompatibleWith("M") Object value) {}

  <M extends Exception> void thrown(@CompatibleWith("M") Object value) throws M {}

  <M> void spread(@CompatibleWith("M") Object value, M... others) {}

  <M> void each(@CompatibleWith("M") Object... values) {}

  String name() {
    return "n";
  }

  <T> T same(T value) {
    return value;
  }

  void calls(List<String> names, Integer boxed, Object any, String text) throws IOException {
    one("a", 1);
    one(1, 2);
    one(1, boxed);
    one(1, 2L);
    one(1, text);
    one(1, name());
    one(1, "x" + 1);
    one(1, (Object) text);
    one(1, null);
    one(1, any);
    one(1, new StringBuilder());
    one(1, names.get(0));
    this.<String>one(1, null);
    this.<Integer>one(1, 3);
    two(1, 2, 3);
    two("s", 2, "t");
    bounded("a", 1);
    bounded(1, 2);
    unused(1);
    each(1, 2);
  }
}
