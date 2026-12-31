package v;

import java.util.List;
import java.util.function.Supplier;

class Shadowed {
    static class Bad {
        List make() {
            return null;
        }
    }

    static class Good {
        String make() {
            return null;
        }
    }

    static class Holder<T extends Bad> {
        T field;

        <T extends Good> void read() {
            Supplier<List<String>> supplier = field::make;
        }
    }
}
