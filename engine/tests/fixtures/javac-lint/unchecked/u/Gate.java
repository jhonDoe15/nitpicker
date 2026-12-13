package u;

import java.util.Collections;
import java.util.List;
import java.util.function.Supplier;

public class Gate {
    static class Holder {
        static List<String> shared = Collections.EMPTY_LIST;
    }

    List<String> fromField() {
        return Collections.EMPTY_LIST;
    }

    static <V> V read(Object value, Class<V> kind) {
        return kind.cast(value);
    }

    Supplier<List<String>> supplier() {
        return () -> Holder.shared;
    }

    Class<? extends Gate> kind() {
        return getClass();
    }
}
