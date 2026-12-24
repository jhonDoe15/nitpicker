package n;

import java.util.ArrayList;
import java.util.List;
import java.util.Objects;

class InferredCasts {
    static <T extends List> T load() {
        return null;
    }

    static <T> T id(T value) {
        return value;
    }

    void silent() {
        Object list = (ArrayList) new ArrayList<>(load());
        List<String> names = (List) Objects.requireNonNull(load());
        List rows = (List) id(id(load()));
    }
}
