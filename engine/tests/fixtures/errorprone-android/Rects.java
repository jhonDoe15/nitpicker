import android.graphics.Rect;
import java.util.function.Consumer;
import java.util.function.Function;
import java.util.function.Predicate;

class Rects {
  Rect area = new Rect();

  void dropped(Rect other) {
    area.intersect(other);
    area.intersect(1, 2, 3, 4);
  }

  void used(Rect other) {
    boolean overlap = area.intersect(other);
    if (area.intersect(1, 2, 3, 4)) {
      work(overlap);
    }
    work(area.intersect(other));
  }

  void otherMethod(Rect a, Rect b) {
    area.setIntersect(a, b);
  }

  void subclassReceiver(Sub sub, Rect other) {
    sub.intersect(other);
  }

  void inLambdas(Rect other) {
    Runnable dropped = () -> area.intersect(other);
    Runnable block = () -> {
      area.intersect(other);
    };
    Function<Rect, Boolean> used = rect -> area.intersect(rect);
    Predicate<Rect> returned = rect -> {
      return area.intersect(rect);
    };
  }

  void references(Rect other) {
    Consumer<Rect> ignored = area::intersect;
    Predicate<Rect> kept = area::intersect;
    Function<Rect, Boolean> mapped = area::intersect;
  }

  void work(boolean ignored) {}

  static class Sub extends Rect {}
}
