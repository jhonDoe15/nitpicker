package cap;

import com.google.errorprone.annotations.CheckReturnValue;
import java.util.List;

@CheckReturnValue
class Undecided {
    static class Base {}

    static class Box<T> {
        static <T> Box<T> of(T value) {
            return new Box<>();
        }

        Box<T> keep() {
            return this;
        }
    }

    void references(List<? extends Base> p) {
        p.stream().map(Box::of).forEach(box -> box.keep());
    }
}
