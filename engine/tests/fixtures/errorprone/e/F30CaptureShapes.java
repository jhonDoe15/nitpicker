package e;

import com.google.errorprone.annotations.CheckReturnValue;
import java.util.List;
import java.util.Map;
import java.util.function.BiConsumer;
import java.util.function.Consumer;

@CheckReturnValue
class F30CaptureShapes<O extends F30CaptureShapes.Base> {
    static class Base {
        Base add(int value) {
            return this;
        }
    }

    static class Box<T extends Base> {
        void each(Consumer<T> consumer) {
        }
    }

    static class Pair<A, B> {
        void both(BiConsumer<A, B> consumer) {
        }
    }

    record Items(List<? extends Base> xs, List<Base> ys) {
        void use() {
            this.xs.forEach(item -> item.add(1));
            xs().forEach(item -> item.add(2));
            ys().forEach(item -> item.add(3));
        }
    }

    List<? extends Base> outer;
    List<Base> plain;
    Box<O> mine;
    Map<? extends CharSequence, Base> keys;
    Pair<Base, ? extends Base> pair;
    List<? extends Base>[][] grid;

    class Inner {
        void use() {
            outer.forEach(item -> item.add(4));
            F30CaptureShapes.this.outer.forEach(item -> item.add(5));
            plain.forEach(item -> item.add(6));
        }
    }

    void shapes(Items items) {
        new Runnable() {
            @Override
            public void run() {
                outer.forEach(item -> item.add(7));
            }
        }.run();
        items.xs().forEach(item -> item.add(8));
        items.ys().forEach(item -> item.add(9));
        mine.each(item -> item.add(10));
        keys.forEach((key, value) -> value.add(11));
        pair.both((first, second) -> {
            first.add(12);
            second.add(13);
        });
        grid[0].clone()[0].forEach(item -> item.add(14));
        grid[0][0].forEach(item -> item.add(15));
    }
}
