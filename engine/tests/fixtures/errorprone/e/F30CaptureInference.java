package e;

import com.google.errorprone.annotations.CheckReturnValue;
import java.util.List;
import java.util.stream.Stream;

@CheckReturnValue
class F30CaptureHandedBack {
    static class Base {
        Base add(int value) {
            return this;
        }
    }

    void inferred(List<? extends Base> param, List<Base> exact, boolean either) {
        param.stream().map(item -> item).forEach(item -> item.add(1));
        Stream.of(param).forEach(list -> list.forEach(item -> item.add(2)));
        (either ? param : exact).forEach(item -> item.add(3));
    }
}
